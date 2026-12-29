//! **Le lien** : le fil qui tient le WebSocket de ce Glucose vers son relais, tant que la porte
//! est ouverte — il s'y relie, s'y relie encore quand le réseau revient, et sert chaque requête
//! sur un fil à elle. Vivant ou pas, et l'attente entre deux essais : la loi commune
//! ([`websocket::relance`]), la même que celle de la salle.

use super::accords::Etat;
use super::http::{self, Contexte, Reponse, Requete};
use super::oauth::Guichet;
use super::Adresses;
use crate::agents::Boite;
use crate::plateforme::piste::Piste;
use crate::plateforme::politique::Sortie;
use crate::plateforme::telecharger_sur;
use crate::plateforme::websocket::relance::{Battement, Relance, Signaux, ECOUTE};
use crate::plateforme::websocket::{self, Canal};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

/// Les requêtes servies en même temps ; au-delà, `503` tout de suite — une IA qui s'emballe ne
/// lance pas mille fils.
const EN_COURS_MAX: usize = 16;
/// Celles d'entre elles que quelqu'un sans clé peut occuper (🐞 436) : une demande d'accord lit un document sur le
/// réseau, chez un serveur que le demandeur choisit, et qui peut traîner. Le reste attend les IA qui ont leur clé.
const SANS_CLE_MAX: usize = 4;
/// Le plus gros document d'identité qu'on lise.
const DOCUMENT_MAX: usize = 64 << 10;

/// **Ce que le lien dit de lui**, pour l'interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EtatDuLien {
    /// Il s'y relie.
    EnRoute,
    /// Relié : les IA trouvent ce Glucose.
    Relie,
    /// Pas relié, et pourquoi ; il réessaie.
    Hors(String),
}

/// **Le lien en marche** : le lâcher l'arrête.
pub struct Lien {
    signaux: Arc<Signaux>,
    pub guichet: Arc<Mutex<Guichet>>,
    pub etat: Arc<Mutex<EtatDuLien>>,
    pub adresses: Adresses,
    fichier: PathBuf,
}

/// **De quoi fermer la porte depuis n'importe quel fil** : arrêter le lien et écrire
/// la porte fermée. Le menu s'en sert ; la notification d'Android aussi, depuis son propre fil —
/// la boucle de Glucose, en pause derrière une autre appli, n'entendrait pas son réveil.
/// Refermer une porte fermée ne change rien.
#[derive(Clone)]
pub struct Fermeture {
    signaux: Arc<Signaux>,
    guichet: Arc<Mutex<Guichet>>,
    fichier: PathBuf,
}

impl Fermeture {
    pub fn fermer(&self) -> Result<(), String> {
        self.signaux.arreter();
        let mut etat = self
            .guichet
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .etat
            .clone();
        etat.ouverte = false;
        super::accords::enregistrer(&self.fichier, &etat)
    }
}

impl Drop for Lien {
    fn drop(&mut self) {
        self.signaux.arreter();
    }
}

impl Lien {
    pub fn fermeture(&self) -> Fermeture {
        Fermeture {
            signaux: Arc::clone(&self.signaux),
            guichet: Arc::clone(&self.guichet),
            fichier: self.fichier.clone(),
        }
    }

    /// Réessayer tout de suite, sans attendre la fin de la pause.
    #[cfg(target_os = "linux")]
    pub fn eprouver(&self) {
        self.signaux.presser();
    }

    pub fn etat(&self) -> EtatDuLien {
        self.etat
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Ce que chaque requête emporte sur son fil.
#[derive(Clone)]
struct Partage {
    adresses: Adresses,
    guichet: Arc<Mutex<Guichet>>,
    fichier: PathBuf,
    boite: Boite,
    places: Places,
}

/// **Les places** des requêtes servies en même temps : toutes, et celles d'entre elles prises sans clé.
#[derive(Clone, Default)]
pub(super) struct Places {
    toutes: Arc<AtomicUsize>,
    sans_cle: Arc<AtomicUsize>,
}

/// **Une place prise**, rendue quand on la lâche — même si le fil qui la tenait s'est arrêté net.
pub(super) struct Place(Vec<Arc<AtomicUsize>>);

impl Places {
    /// Prend une place ; rien s'il n'y en a plus pour cette sorte de requête.
    pub(super) fn prendre(&self, sans_cle: bool) -> Option<Place> {
        let mut place = Place(Vec::new());
        let voulues = [
            (&self.toutes, EN_COURS_MAX, true),
            (&self.sans_cle, SANS_CLE_MAX, sans_cle),
        ];
        for (compte, max, _) in voulues.into_iter().filter(|(_, _, compter)| *compter) {
            let pris = compte.fetch_add(1, Ordering::Relaxed);
            place.0.push(Arc::clone(compte));
            if pris >= max {
                return None;
            }
        }
        Some(place)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        for compte in &self.0 {
            compte.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// **Lance le lien** de ce Glucose, avec l'état de sa porte.
pub fn lancer(racine: &str, etat: Etat, fichier: PathBuf, boite: Boite) -> Lien {
    let adresses = Adresses::nouvelles(racine, &etat.identifiant());
    let lien = Lien {
        signaux: Arc::default(),
        guichet: Arc::new(Mutex::new(Guichet::nouveau(etat))),
        etat: Arc::new(Mutex::new(EtatDuLien::EnRoute)),
        adresses: adresses.clone(),
        fichier: fichier.clone(),
    };
    let partage = Partage {
        adresses,
        guichet: Arc::clone(&lien.guichet),
        fichier,
        boite,
        places: Places::default(),
    };
    let (signaux, etat) = (Arc::clone(&lien.signaux), Arc::clone(&lien.etat));
    let _ = std::thread::Builder::new()
        .name("glucose-porte-publique".into())
        .spawn(move || tourner(&partage, &signaux, &etat));
    lien
}

fn dire(etat: &Mutex<EtatDuLien>, partage: &Partage, nouveau: EtatDuLien) {
    *etat.lock().unwrap_or_else(PoisonError::into_inner) = nouveau;
    partage.boite.reveiller();
}

fn tourner(partage: &Partage, signaux: &Signaux, etat: &Mutex<EtatDuLien>) {
    let mut relance = Relance::default();
    while !signaux.arrete() {
        let secret = partage
            .guichet
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .etat
            .secret_texte();
        let autorisation = format!("Bearer {secret}");
        match websocket::ouvrir(
            Sortie::IaDuNuage,
            &partage.adresses.websocket(),
            &[("Authorization", &autorisation)],
        ) {
            Ok(canal) => {
                dire(etat, partage, EtatDuLien::Relie);
                relance.relie();
                let coupee = Arc::default();
                let raison = servir(canal, partage, signaux, &coupee);
                // Ce qu'elle avait apporté et qui attend encore son tour ne se fera pas (🐞 437).
                coupee.store(true, Ordering::SeqCst);
                crate::dire!("[Glucose] porte publique : {raison}");
                dire(etat, partage, EtatDuLien::Hors(raison));
            }
            Err(e) => dire(etat, partage, EtatDuLien::Hors(e)),
        }
        relance.patienter(signaux);
    }
}

/// **Sert une connexion** jusqu'à ce qu'elle meure ou que la porte se ferme ; rend pourquoi.
fn servir(
    mut canal: Box<dyn Canal>,
    partage: &Partage,
    signaux: &Signaux,
    coupee: &Arc<AtomicBool>,
) -> String {
    let (envoi, reponses) = mpsc::channel::<(f64, Reponse)>();
    let mut pouls = Battement::default();
    loop {
        if signaux.arrete() {
            return "porte fermée".into();
        }
        if let Err(e) = rendre(canal.as_mut(), &reponses, &partage.guichet) {
            return e;
        }
        if let Err(e) = pouls.battre(canal.as_mut(), false, "le relais ne répond plus") {
            return e;
        }
        match canal.recevoir(ECOUTE) {
            Ok(Some(m)) if pouls.pong(&m) => {}
            Ok(Some(m)) => {
                if let Some(requete) = Requete::lire(&m) {
                    repondre_a_part(requete, partage, &envoi, coupee);
                }
            }
            Ok(None) => {}
            Err(e) => return e,
        }
    }
}

/// **Rend les réponses prêtes** — celles dont la clé vaut encore à cet instant ([`Reponse::laisser_partir`]).
pub(super) fn rendre(
    canal: &mut dyn Canal,
    reponses: &mpsc::Receiver<(f64, Reponse)>,
    guichet: &Mutex<Guichet>,
) -> Result<(), String> {
    for (n, reponse) in reponses.try_iter() {
        canal.envoyer(&reponse.laisser_partir(guichet).ecrire(n))?;
    }
    Ok(())
}

/// Une requête, sur son fil : un appel d'outil attend la boucle, un jeton se donne tout de suite.
fn repondre_a_part(
    requete: Requete,
    partage: &Partage,
    envoi: &mpsc::Sender<(f64, Reponse)>,
    coupee: &Arc<AtomicBool>,
) {
    let Some(place) = partage.places.prendre(requete.sans_cle()) else {
        let occupe = Reponse {
            statut: 503,
            entetes: Vec::new(),
            corps: String::new(),
            cle: None,
        };
        let _ = envoi.send((requete.n, occupe));
        return;
    };
    let (p, envoi, coupee) = (partage.clone(), envoi.clone(), Arc::clone(coupee));
    // Un fil qui ne se lance pas lâche ce qu'on lui confiait : la place se rend avec.
    let _ = std::thread::Builder::new()
        .name("glucose-porte-requete".into())
        .spawn(move || {
            let reponse = http::traiter(&requete, &contexte(&p, &chercher, &coupee));
            drop(place);
            let _ = envoi.send((requete.n, reponse));
        });
}

fn contexte<'a>(
    p: &'a Partage,
    chercher: &'a dyn Fn(&str) -> Result<String, String>,
    coupee: &'a Arc<AtomicBool>,
) -> Contexte<'a> {
    Contexte {
        adresses: &p.adresses,
        guichet: &p.guichet,
        fichier: &p.fichier,
        boite: &p.boite,
        chercher,
        maintenant: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        patience: http::ATTENTE_DE_LA_BOUCLE,
        coupee,
    }
}

/// Le document d'identité d'un client : une adresse `https://`, quelques kilo-octets de JSON. Elle vient du client,
/// avant tout accord : elle se lit comme celle d'un inconnu.
pub(super) fn chercher(adresse: &str) -> Result<String, String> {
    let octets = telecharger_sur(
        Sortie::IaDuNuage,
        adresse,
        DOCUMENT_MAX,
        &Piste::d_un_inconnu(),
    )?;
    String::from_utf8(octets).map_err(|_| "pas du texte".to_string())
}
