//! **Les certificats de cet ordinateur**, là où un mandataire ouvre le chiffrement (fiche 530 § 5).
//!
//! Glucose croit les racines de Mozilla, et personne d'autre : celui qui peut ajouter un certificat à l'ordinateur ne
//! doit pas pouvoir lire en silence ce que Glucose échange. Mais une entreprise dont le mandataire ouvre tout y pose le
//! sien, et là plus rien ne passait. Quand une connexion échoue parce que l'autorité est inconnue, la seule poignée de
//! main se refait avec les certificats du système ; s'ils l'acceptent, et alors seulement, Glucose pose la question.
//!
//! **Choisi, le fichier du système remplace les racines embarquées** : il contient celles de Mozilla et celle qu'on y a
//! ajoutée. Illisible ou vide, Glucose s'en tient à Mozilla et le dit.
//!
//! Linux seulement : Windows le fait par WinHTTP, un certificat du trousseau du Mac n'est pas forcément cru, et Android
//! demande du Kotlin.

use super::piste::Piste;
use super::politique::Passe;
use super::sources::Adresse;
use super::websocket;
use rustls::pki_types::pem::{self, PemObject};
use rustls::pki_types::CertificateDer;
use rustls::{CertificateError, ClientConfig, RootCertStore};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Où chaque Linux range ses certificats, après ce que dit `SSL_CERT_FILE`.
const LIEUX: [&str; 5] = [
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/ssl/certs/ca-bundle.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/ca-bundle.pem",
    "/etc/ssl/cert.pem",
];

/// Le fichier dont la présence dit « crus », dans le dossier des réglages.
const CRUS: &str = "certificats-de-l-ordinateur";

/// **Les certificats du système, lus** : tels quels pour les demandes web, réglés pour les liaisons continues.
pub(super) struct Racines {
    certificats: Vec<CertificateDer<'static>>,
    configuration: Arc<ClientConfig>,
}

impl Racines {
    pub(super) fn certificats(&self) -> &[CertificateDer<'static>] {
        &self.certificats
    }

    pub(super) fn configuration(&self) -> Arc<ClientConfig> {
        Arc::clone(&self.configuration)
    }
}

/// **Où en est le choix**, pour « Réglages ».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choix {
    /// Mozilla, et rien n'a demandé autre chose.
    Defaut,
    /// Mozilla, mais ceux de l'ordinateur ouvriraient ce qui échoue.
    Proposes,
    /// Ceux de l'ordinateur.
    Crus,
    /// Choisis, mais leur fichier ne se lit pas : Mozilla.
    Illisibles,
}

/// Ce que la session sait.
struct Etat {
    /// Le fichier du système, s'il y en a un.
    fichier: Option<PathBuf>,
    /// Ce qu'on y a lu, une fois par session.
    lues: Option<Result<Arc<Racines>, String>>,
    choisis: bool,
    /// La question a eu sa chance dans cette session.
    proposes: bool,
    /// La question attend la boucle.
    a_demander: bool,
    reveil: Option<super::Reveil>,
}

impl Etat {
    const fn neuf() -> Self {
        Self {
            fichier: None,
            lues: None,
            choisis: false,
            proposes: false,
            a_demander: false,
            reveil: None,
        }
    }
}

/// L'état de la session. Rien de lent ne se fait dedans : la boucle d'images le regarde à chaque tour.
#[cfg(not(test))]
fn avec<T>(f: impl FnOnce(&mut Etat) -> T) -> T {
    use std::sync::{Mutex, PoisonError};
    static ETAT: Mutex<Etat> = Mutex::new(Etat::neuf());
    f(&mut ETAT.lock().unwrap_or_else(PoisonError::into_inner))
}

/// En épreuve, chaque fil a le sien.
#[cfg(test)]
use tests::avec;

/// **Au lancement**, avant tout ce qui sort : le choix retenu dans ces réglages, et le fichier du système. Il ne se lit
/// qu'au premier besoin.
pub fn au_lancement(reglages: &Path) {
    habiter(reglages, trouver(std::env::var_os("SSL_CERT_FILE"), &LIEUX));
}

/// [`au_lancement`], le fichier donné.
fn habiter(reglages: &Path, fichier: Option<PathBuf>) {
    let choisis = retenu(reglages);
    avec(|e| {
        e.fichier = fichier;
        e.lues = None;
        e.choisis = choisis;
    });
}

/// De quoi réveiller la boucle quand la question est à poser, donné au lancement.
pub fn brancher(reveil: super::Reveil) {
    avec(|e| e.reveil = Some(reveil));
}

/// Le premier de ces fichiers qui existe.
fn trouver(dit: Option<OsString>, lieux: &[&str]) -> Option<PathBuf> {
    let dit = dit.map(PathBuf::from);
    dit.into_iter()
        .chain(lieux.iter().map(PathBuf::from))
        .find(|f| f.is_file())
}

/// **Lit ce fichier de certificats.** Un bloc abîmé n'emporte pas les autres ; aucun certificat est une erreur : ne
/// croire personne fermerait tout.
fn lire(fichier: &Path) -> Result<Racines, String> {
    let blocs = CertificateDer::pem_file_iter(fichier).map_err(|e| e.to_string())?;
    let (mut magasin, mut certificats) = (RootCertStore::empty(), Vec::new());
    for bloc in blocs {
        match bloc {
            Ok(c) if magasin.add(c.clone()).is_ok() => certificats.push(c),
            Err(pem::Error::Io(e)) => return Err(e.to_string()),
            _ => {}
        }
    }
    if certificats.is_empty() {
        return Err("aucun certificat dedans".into());
    }
    Ok(Racines {
        certificats,
        configuration: websocket::configurer(magasin)?,
    })
}

/// Ceux du système, lus une fois, hors du verrou : la boucle d'images n'attend pas le disque.
fn lues() -> Result<Arc<Racines>, String> {
    let (deja, fichier) = avec(|e| (e.lues.clone(), e.fichier.clone()));
    if let Some(deja) = deja {
        return deja;
    }
    let lues = match fichier {
        Some(f) => lire(&f)
            .map(Arc::new)
            .map_err(|e| format!("{} : {e}", f.display())),
        None => Err("aucun fichier trouvé".into()),
    };
    if let Err(e) = &lues {
        crate::dire!(
            "[Glucose] certificats de cet ordinateur illisibles ({e}) : ceux de Mozilla restent"
        );
    }
    avec(|e| e.lues.get_or_insert(lues).clone())
}

/// **Ceux du système, s'il a choisi de les croire** ; rien : ceux de Mozilla. Se demande à chaque connexion, le choix
/// peut changer entre deux.
pub(super) fn choisies() -> Option<Arc<Racines>> {
    if !avec(|e| e.choisis) {
        return None;
    }
    lues().ok()
}

/// **Cette erreur dit-elle que l'autorité est inconnue ?** Rien d'autre ne compte : un certificat expiré ou d'un autre
/// nom n'est pas une affaire de confiance.
pub(super) fn autorite_inconnue(erreur: &(dyn std::error::Error + 'static)) -> bool {
    if let Some(e) = erreur.downcast_ref::<rustls::Error>() {
        return matches!(
            e,
            rustls::Error::InvalidCertificate(CertificateError::UnknownIssuer)
        );
    }
    let enveloppe = erreur.downcast_ref::<std::io::Error>();
    enveloppe
        .and_then(std::io::Error::get_ref)
        .is_some_and(|dedans| autorite_inconnue(dedans))
}

/// **Une autorité inconnue a signé cette adresse** : refait la seule poignée de main avec les certificats du système,
/// sans rien envoyer. Ils l'acceptent : la question attend la boucle. Ils la refusent aussi : quelqu'un d'autre écoute,
/// et rien ne se propose. Sur le fil qui parlait au réseau. Elle redemande le nom : `piste` juge où il mène (🐞 285).
pub(super) fn signaler(adresse: &Adresse, piste: Option<&Piste>, passe: &Passe) {
    if avec(|e| e.choisis || e.proposes) {
        return;
    }
    let Ok(racines) = lues() else {
        return;
    };
    if let Err(e) = websocket::saluer(adresse, &racines.configuration, piste, passe) {
        crate::dire!(
            "[Glucose] {} : les certificats de cet ordinateur n'en veulent pas non plus ({e})",
            adresse.hote
        );
        return;
    }
    // Deux fils ont pu échouer ensemble : une seule question.
    let reveil = avec(|e| {
        let premier = !std::mem::replace(&mut e.proposes, true);
        e.a_demander |= premier;
        e.reveil.clone().filter(|_| premier)
    });
    if let Some(reveil) = reveil {
        reveil();
    }
}

/// La question est-elle à poser ? Ne le dit qu'une fois.
pub fn a_demander() -> bool {
    avec(|e| std::mem::take(&mut e.a_demander))
}

pub fn etat() -> Choix {
    avec(|e| match (e.choisis, &e.lues) {
        (true, Some(Err(_))) => Choix::Illisibles,
        (true, _) => Choix::Crus,
        (false, _) if e.proposes => Choix::Proposes,
        (false, _) => Choix::Defaut,
    })
}

/// A-t-il choisi de les croire ?
pub fn retenu(reglages: &Path) -> bool {
    !reglages.as_os_str().is_empty() && reglages.join(CRUS).exists()
}

/// **Retient son choix, puis le suit dès maintenant.** Défait, la question ne revient pas de cette session : il vient
/// d'y répondre.
pub fn choisir(reglages: &Path, oui: bool) -> std::io::Result<()> {
    retenir(reglages, oui)?;
    avec(|e| {
        e.choisis = oui;
        e.proposes = true;
    });
    Ok(())
}

/// Un dossier de réglages vide n'écrit nulle part (🐞 281).
fn retenir(reglages: &Path, oui: bool) -> std::io::Result<()> {
    if reglages.as_os_str().is_empty() {
        return Err(std::io::Error::other("aucun dossier de réglages"));
    }
    let chemin = reglages.join(CRUS);
    if oui {
        std::fs::create_dir_all(reglages)?;
        return std::fs::write(chemin, b"");
    }
    match std::fs::remove_file(chemin) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
pub(crate) mod tests;
