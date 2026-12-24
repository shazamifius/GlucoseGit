//! **Un serveur signé d'une autorité d'essai**, avec et sans elle dans le fichier du système (fiche 530 § 5). Les
//! certificats viennent de `tests/donnees/mandataire/fabriquer.sh`.

use super::*;
use crate::epreuve::Dossier;
use crate::plateforme::politique::Sortie;
use crate::plateforme::websocket::trames;
use rustls::pki_types::PrivateKeyDer;
use std::cell::RefCell;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

thread_local! {
    static ETAT: RefCell<Etat> = const { RefCell::new(Etat::neuf()) };
}

/// L'état du fil de l'épreuve.
pub(super) fn avec<T>(f: impl FnOnce(&mut Etat) -> T) -> T {
    ETAT.with(|e| f(&mut e.borrow_mut()))
}

/// **Un poste d'épreuve** : ses réglages et son fichier de certificats ; l'état s'oublie quand il s'en va.
pub(crate) struct Poste(Dossier);

impl Drop for Poste {
    fn drop(&mut self) {
        avec(|e| *e = Etat::neuf());
    }
}

impl Poste {
    /// Rien n'y est choisi ; `fichier`, une des données d'épreuve, est celui du système.
    fn neuf(fichier: &str) -> Self {
        let poste = Self(Dossier::nouveau("certificats"));
        avec(|e| *e = Etat::neuf());
        habiter(&poste.0, Some(donnee(fichier)));
        poste
    }

    /// Une connexion vient d'échouer, et les certificats du poste l'ouvriraient.
    pub(crate) fn qui_propose() -> Self {
        let poste = Self::neuf("autorite.pem");
        avec(|e| (e.proposes, e.a_demander) = (true, true));
        poste
    }

    pub(crate) fn reglages(&self) -> &Path {
        &self.0
    }
}

fn donnee(nom: &str) -> PathBuf {
    let donnees = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/donnees/mandataire");
    donnees.join(nom)
}

/// **Un serveur chiffré sur cette machine**, sous ce certificat. De chaque connexion il dit : `refus`, si le client n'a
/// pas voulu du certificat ; sinon la première ligne de sa demande, vide s'il n'a fait que saluer.
fn serveur(certificat: &str) -> (u16, Receiver<String>) {
    let chaine = CertificateDer::pem_file_iter(donnee(certificat))
        .expect("le certificat d'épreuve (fabriquer.sh)")
        .collect::<Result<Vec<_>, _>>()
        .expect("il se lit");
    let cle = PrivateKeyDer::from_pem_file(donnee("serveur.cle")).expect("sa clé");
    let ring = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = rustls::ServerConfig::builder_with_provider(ring)
        .with_safe_default_protocol_versions()
        .expect("ses versions")
        .with_no_client_auth()
        .with_single_cert(chaine, cle)
        .expect("un certificat et sa clé");
    // Sans tickets : rien ne s'écrit à un client qui vient de saluer et de partir.
    config.send_tls13_tickets = 0;
    let config = Arc::new(config);
    let ecoute = TcpListener::bind(("127.0.0.1", 0)).expect("un port");
    let port = ecoute.local_addr().expect("son adresse").port();
    let (dire, vus) = channel();
    std::thread::spawn(move || {
        for tcp in ecoute.incoming().flatten() {
            servir(tcp, &config, &dire);
        }
    });
    (port, vus)
}

fn servir(mut tcp: TcpStream, config: &Arc<rustls::ServerConfig>, dire: &Sender<String>) {
    tcp.set_read_timeout(Some(Duration::from_secs(10))).ok();
    let mut tls = rustls::ServerConnection::new(Arc::clone(config)).expect("un serveur");
    while tls.is_handshaking() {
        if tls.complete_io(&mut tcp).is_err() {
            dire.send("refus".into()).ok();
            return;
        }
    }
    let mut flux = rustls::StreamOwned::new(tls, tcp);
    let demande = lire_les_entetes(&mut flux);
    let premiere = demande.lines().next().unwrap_or_default();
    dire.send(premiere.into()).ok();
    let cle = demande
        .lines()
        .find_map(|l| l.strip_prefix("Sec-WebSocket-Key: "));
    let reponse = match cle {
        Some(cle) => format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
             Sec-WebSocket-Accept: {}\r\n\r\n",
            trames::acceptation(cle.trim())
        ),
        None => "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nbien".into(),
    };
    flux.write_all(reponse.as_bytes()).ok();
    flux.flush().ok();
    // Jusqu'à ce que le client s'en aille.
    let mut reste = [0u8; 512];
    while flux.read(&mut reste).is_ok_and(|n| n > 0) {}
}

fn lire_les_entetes(flux: &mut impl Read) -> String {
    let (mut lus, mut octet) = (Vec::new(), [0u8; 1]);
    while !lus.ends_with(b"\r\n\r\n") && flux.read(&mut octet).is_ok_and(|n| n == 1) {
        lus.push(octet[0]);
    }
    String::from_utf8_lossy(&lus).into_owned()
}

/// Ce que le serveur dit de la connexion suivante.
fn vu(vus: &Receiver<String>) -> String {
    vus.recv_timeout(Duration::from_secs(10))
        .expect("une connexion")
}

fn plus_rien(vus: &Receiver<String>) -> bool {
    vus.recv_timeout(Duration::from_millis(200)).is_err()
}

/// Une demande web, par le vrai chemin.
fn telecharger(port: u16) -> Result<Vec<u8>, String> {
    let url = format!("https://127.0.0.1:{port}/");
    crate::plateforme::telecharger(Sortie::MisesAJour, &url, 1 << 10)
}

/// Une liaison continue, par le vrai chemin.
fn relier(port: u16) -> Result<Box<dyn websocket::Canal>, String> {
    websocket::ouvrir(Sortie::Partage, &format!("wss://127.0.0.1:{port}/"), &[])
}

const DEMANDE: &str = "GET / HTTP/1.1";

/// **Sans son accord, rien n'est cru** ; la seconde poignée de main n'envoie rien, réveille la boucle, et la question
/// ne vient qu'une fois par session.
#[test]
fn mandataire_530_le_defaut_refuse_et_propose_une_fois() {
    let _poste = Poste::neuf("autorite.pem");
    let reveils = Arc::new(AtomicUsize::new(0));
    let compte = Arc::clone(&reveils);
    brancher(Arc::new(move || {
        compte.fetch_add(1, Ordering::SeqCst);
    }));
    let (port, vus) = serveur("serveur.pem");
    assert_eq!(etat(), Choix::Defaut);
    assert!(telecharger(port).is_err());
    assert_eq!(vu(&vus), "refus");
    assert_eq!(vu(&vus), "", "la poignée de main seule");
    assert_eq!(reveils.load(Ordering::SeqCst), 1);
    assert_eq!(etat(), Choix::Proposes);
    assert!(a_demander() && !a_demander(), "une fois");
    assert!(telecharger(port).is_err(), "proposé n'est pas accepté");
    assert_eq!(vu(&vus), "refus");
    assert!(plus_rien(&vus), "elle ne se refait pas");
    assert!(!a_demander());
}

/// Le canevas partagé échoue et propose comme une demande web.
#[test]
fn mandataire_530_une_liaison_refusee_propose_aussi() {
    let _poste = Poste::neuf("autorite.pem");
    let (port, vus) = serveur("serveur.pem");
    assert!(relier(port).is_err());
    assert_eq!(vu(&vus), "refus");
    assert_eq!(vu(&vus), "", "la poignée de main seule");
    assert!(a_demander());
}

/// **Choisis, ils ouvrent les deux chemins, dans la même session** ; défaits, une liaison déjà ouverte se referme, et
/// la suivante est refusée.
#[test]
fn mandataire_530_le_choix_ouvre_et_se_defait_en_cours_de_session() {
    let poste = Poste::neuf("autorite.pem");
    let (port, vus) = serveur("serveur.pem");
    choisir(poste.reglages(), true).expect("retenu");
    assert_eq!(etat(), Choix::Crus);
    assert_eq!(telecharger(port), Ok(b"bien".to_vec()));
    assert_eq!(vu(&vus), DEMANDE);
    let mut canal = relier(port).expect("la liaison s'ouvre");
    assert_eq!(vu(&vus), DEMANDE);
    assert_eq!(canal.recevoir(Duration::from_millis(50)), Ok(None));
    choisir(poste.reglages(), false).expect("défait");
    assert!(
        canal.recevoir(Duration::from_millis(50)).is_err(),
        "une liaison lue par un autre ne survit pas au refus"
    );
    drop(canal);
    assert!(telecharger(port).is_err() && relier(port).is_err());
    assert_eq!(vu(&vus), "refus");
    assert_eq!(vu(&vus), "refus");
    assert!(!a_demander(), "il vient d'y répondre");
}

/// **Rien ne se propose quand cela ne marcherait pas** : un certificat expiré, celui d'un autre nom, une autorité que
/// l'ordinateur ne connaît pas non plus. Et les croire n'ouvre aucun des trois.
#[test]
fn mandataire_530_ce_que_l_ordinateur_refuse_ne_propose_rien() {
    for (certificat, fichier) in [
        ("expire.pem", "autorite.pem"),
        ("autre-nom.pem", "autorite.pem"),
        ("serveur.pem", "autre-nom.pem"),
    ] {
        let poste = Poste::neuf(fichier);
        let (port, _vus) = serveur(certificat);
        assert!(telecharger(port).is_err(), "{certificat}");
        assert!(relier(port).is_err(), "{certificat}");
        assert!(!a_demander(), "{certificat} sous {fichier}");
        assert_eq!(etat(), Choix::Defaut, "{certificat} sous {fichier}");
        choisir(poste.reglages(), true).expect("retenu");
        assert!(telecharger(port).is_err(), "cru : {certificat}");
        assert!(relier(port).is_err(), "cru : {certificat}");
    }
}

/// L'autorité inconnue se reconnaît sous ses enveloppes, et elle seule.
#[test]
fn mandataire_530_seule_l_autorite_inconnue_se_reconnait() {
    let sous =
        |e: CertificateError| std::io::Error::new(ErrorKind::InvalidData, rustls::Error::from(e));
    assert!(autorite_inconnue(&rustls::Error::from(
        CertificateError::UnknownIssuer
    )));
    assert!(autorite_inconnue(&sous(CertificateError::UnknownIssuer)));
    let deux_fois = std::io::Error::other(sous(CertificateError::UnknownIssuer));
    assert!(autorite_inconnue(&deux_fois));
    for autre in [
        CertificateError::Expired,
        CertificateError::NotValidForName,
        CertificateError::Revoked,
    ] {
        assert!(!autorite_inconnue(&sous(autre.clone())), "{autre:?}");
    }
    assert!(!autorite_inconnue(&std::io::Error::from(
        ErrorKind::TimedOut
    )));
}

/// Le choix dure d'un lancement à l'autre, et se défait pour de bon.
#[test]
fn mandataire_530_le_choix_se_retient_et_se_defait() {
    let poste = Poste::neuf("autorite.pem");
    let relancer = || habiter(poste.reglages(), Some(donnee("autorite.pem")));
    assert!(!retenu(poste.reglages()) && choisies().is_none());
    choisir(poste.reglages(), true).expect("retenu");
    relancer();
    assert!(choisies().is_some(), "au lancement suivant");
    choisir(poste.reglages(), false).expect("défait");
    relancer();
    assert!(!retenu(poste.reglages()) && choisies().is_none());
    assert!(
        choisir(Path::new(""), true).is_err(),
        "nulle part où l'écrire"
    );
    assert!(choisies().is_none(), "pas retenu, pas suivi");
}

/// **Un fichier illisible ou vide laisse Mozilla**, sans jamais tomber ; un bloc abîmé n'emporte pas les autres.
#[test]
fn mandataire_530_un_fichier_illisible_laisse_mozilla() {
    let poste = Poste::neuf("autorite.pem");
    let (port, vus) = serveur("serveur.pem");
    choisir(poste.reglages(), true).expect("retenu");
    let essai = poste.reglages().join("essai.pem");
    let abime = "-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----\n";
    for contenu in ["", "pas un certificat", abime] {
        std::fs::write(&essai, contenu).expect("écrit");
        habiter(poste.reglages(), Some(essai.clone()));
        assert!(choisies().is_none(), "{contenu:?}");
        assert_eq!(etat(), Choix::Illisibles, "{contenu:?}");
    }
    habiter(poste.reglages(), Some(poste.reglages().join("absent.pem")));
    assert!(choisies().is_none());
    assert!(telecharger(port).is_err());
    assert_eq!(vu(&vus), "refus");
    let bon = std::fs::read_to_string(donnee("autorite.pem")).expect("lu");
    std::fs::write(&essai, format!("{abime}{bon}")).expect("écrit");
    habiter(poste.reglages(), Some(essai));
    assert_eq!(choisies().map(|r| r.certificats().len()), Some(1));
}

/// `SSL_CERT_FILE` d'abord, puis le premier des lieux connus qui existe.
#[test]
fn mandataire_530_le_fichier_du_systeme_se_trouve() {
    let d = Dossier::nouveau("certificats-lieux");
    let ici = |nom: &str| d.join(nom).to_str().expect("un chemin lisible").to_string();
    let (dit, premier, second) = (ici("dit"), ici("premier"), ici("second"));
    std::fs::write(&dit, "").expect("écrit");
    std::fs::write(&second, "").expect("écrit");
    let lieux = [premier.as_str(), second.as_str()];
    let trouve = |dit: Option<&str>| trouver(dit.map(OsString::from), &lieux);
    assert_eq!(trouve(Some(&dit)), Some(PathBuf::from(&dit)));
    for sans in [None, Some(""), Some(premier.as_str())] {
        assert_eq!(trouve(sans), Some(PathBuf::from(&second)), "{sans:?}");
    }
    assert_eq!(trouver(None, &lieux[..1]), None);
}

/// **La seconde poignée de main suit la même piste** (🐞 285) : elle redemande le nom, qui dit maintenant « maison ».
/// Rien n'y va, et rien ne se propose.
#[test]
fn mandataire_285_la_seconde_poignee_de_main_n_ouvre_pas_la_maison() {
    use crate::plateforme::piste::tests::{mettre_dehors, nommer, questions};
    let _poste = Poste::neuf("autorite.pem");
    let (port, vus) = serveur("serveur.pem");
    let site = format!("127.0.0.1:{port}");
    mettre_dehors(&format!("http://{site}"));
    let maison = TcpListener::bind(("127.0.0.1", 0)).expect("un port");
    maison.set_nonblocking(true).expect("réglé");
    let nas = maison.local_addr().expect("son adresse").to_string();
    let url = "https://change-285-tls.invalid/";
    nommer(url, &[&[&site], &[&nas]]);
    assert!(crate::plateforme::telecharger(Sortie::MisesAJour, url, 1 << 10).is_err());
    assert_eq!(vu(&vus), "refus");
    assert_eq!(questions(url), 2, "elle a bien voulu se faire");
    assert!(maison.accept().is_err(), "la maison n'a rien reçu");
    assert!(!a_demander());
}
