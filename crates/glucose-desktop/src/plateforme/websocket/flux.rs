//! **Le WebSocket hors de Windows** : une connexion TCP, chiffrée par `rustls` et les racines de
//! Mozilla pour `wss://` (comme `ureq`, decisions/05 et 16), en clair pour `ws://` (les épreuves,
//! un relais sur la même machine), et les trames de [`super::trames`].
//!
//! Un seul fil la tient : `recevoir` lit avec un délai, et c'est entre deux lectures qu'on
//! écrit. `rustls` ne se partage pas entre deux fils, et n'a pas à l'être.

use super::trames::{self, Decodeur, Trame};
use super::Canal;
use crate::plateforme::mandataire;
use crate::plateforme::piste::{self, Piste};
use crate::plateforme::politique::Passe;
use crate::plateforme::sources::Adresse;
use crate::plateforme::DELAI;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// Ce qu'on lit et écrit : la connexion nue, ou chiffrée.
trait LireEcrire: Read + Write + Send {}
impl<T: Read + Write + Send> LireEcrire for T {}

struct Flux {
    flux: Box<dyn LireEcrire>,
    /// Une copie de la connexion TCP, pour régler le délai de lecture sous `rustls`.
    tcp: TcpStream,
    decodeur: Decodeur,
    /// Ce qui l'a ouverte : qui l'on croyait alors.
    config: Arc<rustls::ClientConfig>,
    /// Le code par lequel le relais l'a fermée.
    ferme_par: Option<u16>,
}

/// **Pourquoi la connexion ne s'ouvre pas** ; le chiffrement garde son erreur, qui dit si l'autorité est inconnue.
enum Manque {
    Chiffrement(std::io::Error),
    Autre(String),
}

impl From<String> for Manque {
    fn from(phrase: String) -> Self {
        Self::Autre(phrase)
    }
}

impl From<Manque> for String {
    fn from(manque: Manque) -> Self {
        match manque {
            Manque::Chiffrement(e) => format!("chiffrement : {e}"),
            Manque::Autre(phrase) => phrase,
        }
    }
}

impl Manque {
    /// Sa phrase ; une autorité inconnue se signale d'abord.
    fn dire(self, adresse: &Adresse, passe: &Passe) -> String {
        #[cfg(target_os = "linux")]
        if let Self::Chiffrement(e) = &self {
            if crate::plateforme::certificats::autorite_inconnue(e) {
                crate::plateforme::certificats::signaler(adresse, None, passe);
            }
        }
        #[cfg(not(target_os = "linux"))]
        let _ = (adresse, passe);
        self.into()
    }
}

/// **Ouvre** : la connexion, le chiffrement s'il le faut, puis la poignée de main.
pub(super) fn ouvrir(
    adresse: &Adresse,
    entetes: &[(&str, &str)],
    passe: &Passe,
) -> Result<Box<dyn Canal>, String> {
    let config = configuration()?;
    let (flux, tcp) = joindre(adresse, &config, None, passe).map_err(|m| m.dire(adresse, passe))?;
    let mut f = Flux {
        flux,
        tcp,
        decodeur: Decodeur::d_un_serveur(),
        config,
        ferme_par: None,
    };
    f.poignee_de_main(adresse, entetes)?;
    Ok(Box::new(f))
}

/// **La seule poignée de main**, sous ces racines, par le même chemin et sur la même piste : rien d'autre ne part.
#[cfg(target_os = "linux")]
pub(in crate::plateforme) fn saluer(
    adresse: &Adresse,
    config: &Arc<rustls::ClientConfig>,
    piste: Option<&Piste>,
    passe: &Passe,
) -> Result<(), String> {
    joindre(adresse, config, piste, passe)
        .map(drop)
        .map_err(String::from)
}

/// La connexion jusqu'à cette adresse, chiffrée s'il le faut, et de quoi régler son délai. Sans `piste`, c'est
/// l'utilisateur qui a choisi l'adresse.
fn joindre(
    adresse: &Adresse,
    config: &Arc<rustls::ClientConfig>,
    piste: Option<&Piste>,
    passe: &Passe,
) -> Result<(Box<dyn LireEcrire>, TcpStream), Manque> {
    // Le mandataire de l'entreprise, s'il y en a un : la connexion va jusqu'à lui, il perce un tunnel, et le
    // chiffrement se fait dedans, avec le relais — il ne lit rien.
    let mandataire = mandataire::pour(adresse)?;
    let (hote, port) = match &mandataire {
        Some(m) => (m.hote.as_str(), m.port),
        None => (adresse.hote.as_str(), adresse.port),
    };
    // Le mandataire, souvent de la maison, ne se juge pas.
    let piste = piste.filter(|_| mandataire.is_none());
    let tcp = connecter(hote, port, piste, passe)?;
    let horloge = tcp.try_clone().map_err(|e| format!("connexion : {e}"))?;
    // Qui se tait pendant qu'on se présente ne retient pas le fil sans fin.
    horloge.set_read_timeout(Some(DELAI)).ok();
    let mut flux: Box<dyn LireEcrire> = Box::new(tcp);
    if let Some(m) = &mandataire {
        if m.securise {
            flux = chiffrer(flux, &m.hote, config)?;
        }
        m.percer(&mut *flux, (&adresse.hote, adresse.port))?;
    }
    if adresse.securise {
        flux = chiffrer(flux, &adresse.hote, config)?;
    }
    Ok((flux, horloge))
}

/// Ce flux, chiffré vers `hote`, la poignée de main finie : c'est elle qui dit si l'on croit ce serveur.
fn chiffrer(
    mut flux: Box<dyn LireEcrire>,
    hote: &str,
    config: &Arc<rustls::ClientConfig>,
) -> Result<Box<dyn LireEcrire>, Manque> {
    let nom = rustls::pki_types::ServerName::try_from(hote.to_string())
        .map_err(|e| format!("nom du serveur : {e}"))?;
    let mut client = rustls::ClientConnection::new(Arc::clone(config), nom)
        .map_err(|e| format!("chiffrement : {e}"))?;
    // `complete_io` peut rendre la main au milieu, quand un délai coupe une réponse commencée.
    while client.is_handshaking() {
        client.complete_io(&mut flux).map_err(Manque::Chiffrement)?;
    }
    Ok(Box::new(rustls::StreamOwned::new(client, flux)))
}

/// La première adresse du nom qui réponde, dans le délai de chaque étape ; `piste` juge celles qu'on va joindre.
fn connecter(
    hote: &str,
    port: u16,
    piste: Option<&Piste>,
    passe: &Passe,
) -> Result<TcpStream, String> {
    let ou = piste::resoudre(hote, port, passe).map_err(|e| format!("{hote} : {e}"))?;
    if let Some(piste) = piste {
        piste.admettre(&ou)?;
    }
    let mut derniere = format!("{hote} : aucune adresse");
    for a in ou {
        match TcpStream::connect_timeout(&a, DELAI) {
            Ok(tcp) => {
                // Un message part dès qu'il est écrit : rien ne le retient pour en grouper d'autres.
                tcp.set_nodelay(true).ok();
                tcp.set_write_timeout(Some(DELAI)).ok();
                return Ok(tcp);
            }
            Err(e) => derniere = format!("{a} : {e}"),
        }
    }
    Err(derniere)
}

/// **Qui l'on croit maintenant** : Mozilla ; sous Linux, les certificats de cet ordinateur s'il l'a choisi. Se demande
/// à chaque connexion.
fn configuration() -> Result<Arc<rustls::ClientConfig>, String> {
    #[cfg(target_os = "linux")]
    if let Some(racines) = crate::plateforme::certificats::choisies() {
        return Ok(racines.configuration());
    }
    de_mozilla()
}

/// Celle d'`ureq` : le fournisseur `ring`, ces racines, aucune authentification du client.
pub(in crate::plateforme) fn configurer(
    racines: rustls::RootCertStore,
) -> Result<Arc<rustls::ClientConfig>, String> {
    let ring = Arc::new(rustls::crypto::ring::default_provider());
    rustls::ClientConfig::builder_with_provider(ring)
        .with_safe_default_protocol_versions()
        .map(|b| Arc::new(b.with_root_certificates(racines).with_no_client_auth()))
        .map_err(|e| format!("chiffrement : {e}"))
}

/// Les racines de Mozilla, embarquées. Faite une fois.
fn de_mozilla() -> Result<Arc<rustls::ClientConfig>, String> {
    static CONFIG: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            configurer(rustls::RootCertStore {
                roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
            })
        })
        .clone()
}

impl Flux {
    /// **Croit-on encore ce qui l'a ouverte ?** Les certificats de l'ordinateur défaits dans « Réglages », une liaison
    /// qu'ils avaient ouverte se referme : celui qui les a posés la lirait encore. Une de Mozilla reste.
    fn encore_crue(&self) -> Result<(), String> {
        if Arc::ptr_eq(&self.config, &de_mozilla()?) || Arc::ptr_eq(&self.config, &configuration()?)
        {
            return Ok(());
        }
        Err("les certificats de cet ordinateur ne sont plus crus".into())
    }

    fn poignee_de_main(&mut self, a: &Adresse, entetes: &[(&str, &str)]) -> Result<(), String> {
        let cle = trames::cle_neuve()?;
        let hote = if a.port == if a.securise { 443 } else { 80 } {
            a.hote.clone()
        } else {
            format!("{}:{}", a.hote, a.port)
        };
        let demande = trames::demande(&hote, &a.chemin, &cle, entetes);
        self.ecrire(demande.as_bytes())?;
        let debut = Instant::now();
        let mut recu = Vec::new();
        loop {
            if let Some(n) = trames::lire_la_reponse(&recu, &cle)? {
                // Ce qui suit les en-têtes, s'il en est venu, est déjà des trames.
                self.decodeur.pousser(&recu[n..]);
                return Ok(());
            }
            let reste = DELAI.saturating_sub(debut.elapsed());
            match self.lire(reste.max(Duration::from_millis(1)))? {
                Some(o) => recu.extend_from_slice(&o),
                None if debut.elapsed() >= DELAI => {
                    return Err("le relais ne répond pas à l'ouverture".into())
                }
                None => {}
            }
        }
    }

    fn ecrire(&mut self, octets: &[u8]) -> Result<(), String> {
        self.flux
            .write_all(octets)
            .and_then(|()| self.flux.flush())
            .map_err(|e| format!("envoi : {e}"))
    }

    /// Ce qui arrive avant `delai`, `None` s'il n'arrive rien ; la fin du flux est une erreur.
    fn lire(&mut self, delai: Duration) -> Result<Option<Vec<u8>>, String> {
        self.tcp
            .set_read_timeout(Some(delai.max(Duration::from_millis(1))))
            .map_err(|e| format!("délai : {e}"))?;
        let mut tampon = vec![0u8; 64 << 10];
        match self.flux.read(&mut tampon) {
            Ok(0) => Err("le relais a fermé la connexion".into()),
            Ok(n) => {
                tampon.truncate(n);
                Ok(Some(tampon))
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => Ok(None),
            Err(e) if e.kind() == ErrorKind::Interrupted => Ok(None),
            Err(e) => Err(format!("lecture : {e}")),
        }
    }
}

impl Canal for Flux {
    fn envoyer(&mut self, texte: &str) -> Result<(), String> {
        let masque = crate::plateforme::hasard::octets::<4>()?;
        self.ecrire(&trames::ecrire(
            &Trame::Texte(texte.to_string()),
            Some(masque),
        ))
    }

    fn recevoir(&mut self, delai: Duration) -> Result<Option<String>, String> {
        self.encore_crue()?;
        let debut = Instant::now();
        loop {
            while let Some(trame) = self.decodeur.suivante()? {
                match trame {
                    Trame::Texte(t) => return Ok(Some(t)),
                    Trame::Ping(charge) => {
                        let masque = crate::plateforme::hasard::octets::<4>()?;
                        self.ecrire(&trames::ecrire(&Trame::Pong(charge), Some(masque)))?;
                    }
                    Trame::Fermeture(code) => {
                        self.ferme_par = code;
                        return Err(format!("le relais a fermé la connexion ({code:?})"));
                    }
                    Trame::Pong(_) | Trame::Binaire(_) => {}
                }
            }
            let reste = delai.saturating_sub(debut.elapsed());
            match self.lire(reste)? {
                Some(o) => self.decodeur.pousser(&o),
                None if debut.elapsed() >= delai => return Ok(None),
                None => {}
            }
        }
    }

    fn ferme_par(&self) -> Option<u16> {
        self.ferme_par
    }
}

impl Drop for Flux {
    /// Dit au revoir (§ 5.5.1) ; s'il est trop tard, la connexion se ferme quand même.
    fn drop(&mut self) {
        if let Ok(masque) = crate::plateforme::hasard::octets::<4>() {
            let _ = self.ecrire(&trames::ecrire(&Trame::Fermeture(Some(1000)), Some(masque)));
        }
    }
}
