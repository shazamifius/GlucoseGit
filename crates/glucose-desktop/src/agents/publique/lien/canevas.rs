//! **La porte d'un canevas partagé** (PORTE-CANEVAS-1, fiche 641) : un second lien vers le relais, à l'adresse que tous les
//! administrateurs du canevas partagent. Un seul y répond, les autres attendent ; c'est le relais qui le dit.
//!
//! ```text
//! ← {"t":"porte","sert":<c'est moi>,"present":<quelqu'un répond>}      → {"t":"rendre"}    je m'en vais, un autre peut répondre
//!                                                                      → {"t":"prendre"}   je réponds d'ici : un clic, jamais seul
//! ```
//!
//! # Ce que fait chaque fin
//!
//! * **Une demande avant le mot `porte`** : un relais d'avant, qui ne sait pas départager deux appareils. On se retire, et l'on ne
//!   réessaie qu'à la prochaine arrivée dans la salle.
//! * **Le relais ferme avec [`REMPLACEE`]** : un autre Glucose a pris cette porte, sous le même secret d'appareil. Un fil ne tient
//!   qu'une connexion à la fois et lâche l'ancienne avant d'ouvrir la neuve : la neuve n'est donc pas la sienne. Se rouvrir seul la
//!   chasserait à son tour, sans fin.
//! * **Toute autre coupure** : on se relie, comme les autres liens.
//! * **On s'en va** : ce qui est fait se répond, la salle reçoit ce qui s'est écrit, puis la porte se rend. Si la salle ne l'a pas
//!   à temps, rien ne se dit : un autre appareil n'aurait pas ce que l'IA croit écrit, et le relais ne lui passera pas la main seul.

use super::{rendre, repondre_a_part, Partage, Places};
use crate::agents::json::Json;
use crate::agents::publique::accords::Etat;
use crate::agents::publique::http::{Reponse, Requete};
use crate::agents::publique::oauth::Guichet;
use crate::agents::publique::Adresses;
use crate::agents::Boite;
use crate::plateforme::politique::Sortie;
use crate::plateforme::websocket::relance::{Battement, Relance, Signaux, ECOUTE};
use crate::plateforme::websocket::{self, Canal};
use crate::salle::lien::en_route::{EnRoute, DEPART};
use crate::salle::lien::registre;
use glucose_core::salle::code;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::Instant;

/// Le code par lequel le relais ferme une connexion dont la porte est prise (`outils/porte/src/index.js`).
const REMPLACEE: u16 = 4000;

/// **Qui répond aux IA de ce canevas**, vu d'ici.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tour {
    /// Pas relié, ou le relais ne l'a pas encore dit.
    Inconnu,
    /// Ce Glucose.
    Ici,
    /// Pas lui : il attend. `present` : un autre appareil répond.
    Ailleurs { present: bool },
    /// Un autre Glucose a pris cette porte : elle ne se rouvre pas seule.
    Prise,
    /// Le relais ne sait pas départager deux appareils.
    RelaisDAvant,
}

/// **La porte en marche** : la lâcher la rend.
pub struct Porte {
    signaux: Arc<Signaux>,
    pub guichet: Arc<Mutex<Guichet>>,
    tour: Arc<Mutex<Tour>>,
    /// L'utilisateur veut que ce Glucose réponde.
    voulu: Arc<AtomicBool>,
    pub adresse: String,
    /// Se coupe quand le fil a fini.
    fini: Option<mpsc::Receiver<()>>,
}

impl Drop for Porte {
    fn drop(&mut self) {
        self.signaux.arreter();
    }
}

impl Porte {
    pub fn tour(&self) -> Tour {
        *self.tour.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Réessayer tout de suite, sans attendre la fin de la pause.
    #[cfg(target_os = "linux")]
    pub fn eprouver(&self) {
        self.signaux.presser();
    }

    /// **« Répondre d'ici »** : la porte se prend au prochain tour du fil, ou dès qu'il est relié.
    pub fn repondre_d_ici(&self) {
        self.voulu.store(true, Ordering::SeqCst);
        self.signaux.presser();
    }

    /// **De quoi attendre son départ**, si elle répond aux IA ; une autre n'a rien à rendre.
    pub fn depart(&mut self) -> Option<Depart> {
        let repond = self.tour() == Tour::Ici;
        self.fini.take().filter(|_| repond).map(Depart)
    }
}

/// La fin du fil d'une porte qu'on a lâchée.
pub struct Depart(mpsc::Receiver<()>);

impl Depart {
    /// Attend qu'elle soit rendue ; au plus [`DEPART`], et le tour d'écoute où elle l'apprend.
    pub fn attendre(self) {
        let _ = self.0.recv_timeout(DEPART + 2 * ECOUTE);
    }
}

/// **Ce qu'il faut pour l'ouvrir.**
pub struct Ouverture {
    /// Le relais.
    pub racine: String,
    pub porte: code::Porte,
    /// La graine de cet appareil.
    pub graine: [u8; 32],
    pub registre: registre::Partage,
    pub en_route: EnRoute,
}

/// Ce que le fil garde d'une connexion à l'autre.
struct Fil {
    partage: Partage,
    en_route: EnRoute,
    autorisation: String,
    appareil: String,
    signaux: Arc<Signaux>,
    tour: Arc<Mutex<Tour>>,
    voulu: Arc<AtomicBool>,
}

/// Pourquoi une connexion finit.
enum Fin {
    Coupee(String),
    /// On n'y revient pas de soi-même.
    PourDeBon(Tour),
    Partie,
}

/// **Ouvre la porte de ce canevas.**
pub fn lancer(o: Ouverture, boite: Boite) -> Result<Porte, String> {
    let guichet = Arc::new(Mutex::new(Guichet::du_canevas(o.registre, Etat::neuf()?)));
    let (signaux, tour) = (
        Arc::<Signaux>::default(),
        Arc::new(Mutex::new(Tour::Inconnu)),
    );
    let (tenu, fini) = mpsc::channel();
    let voulu = Arc::<AtomicBool>::default();
    let adresses = Adresses::nouvelles(&o.racine, &o.porte.adresse());
    let adresse = adresses.mcp();
    let fil = Fil {
        partage: Partage {
            adresses,
            guichet: Arc::clone(&guichet),
            // Rien ne s'y écrit : ses accès sont au registre.
            fichier: PathBuf::new(),
            boite,
            places: Places::default(),
        },
        en_route: o.en_route,
        autorisation: format!("Bearer {}", o.porte.secret()),
        appareil: o.porte.secret_d_appareil(&o.graine),
        signaux: Arc::clone(&signaux),
        tour: Arc::clone(&tour),
        voulu: Arc::clone(&voulu),
    };
    let porte = Porte {
        signaux,
        guichet,
        tour,
        voulu,
        adresse,
        fini: Some(fini),
    };
    std::thread::Builder::new()
        .name("glucose-porte-canevas".into())
        .spawn(move || {
            // Lâché le dernier : qui attend la fin trouve tout rendu.
            let _tenu = tenu;
            let fil = fil;
            fil.tourner();
        })
        .map_err(|e| format!("fil de la porte : {e}"))?;
    Ok(porte)
}

impl Fil {
    fn dire(&self, tour: Tour) {
        *self.tour.lock().unwrap_or_else(PoisonError::into_inner) = tour;
        self.partage.boite.reveiller();
    }

    fn tourner(&self) {
        let mut relance = Relance::default();
        while !self.signaux.arrete() {
            let raison = match websocket::ouvrir(
                Sortie::IaDuNuage,
                &self.partage.adresses.websocket(),
                &[
                    ("Authorization", &self.autorisation),
                    ("x-glucose-appareil", &self.appareil),
                ],
            ) {
                Ok(canal) => {
                    relance.relie();
                    let coupee = Arc::default();
                    let fin = self.servir(canal, &coupee);
                    // Ce qu'elle avait apporté et qui attend encore son tour ne se fera pas (🐞 437).
                    coupee.store(true, Ordering::SeqCst);
                    match fin {
                        Fin::Coupee(raison) => raison,
                        Fin::PourDeBon(tour) => return self.dire(tour),
                        Fin::Partie => return,
                    }
                }
                Err(e) => e,
            };
            crate::dire!("[Glucose] porte du canevas : {raison}");
            self.dire(Tour::Inconnu);
            relance.patienter(&self.signaux);
        }
    }

    /// **Une connexion**, jusqu'à sa fin.
    fn servir(&self, mut canal: Box<dyn Canal>, coupee: &Arc<AtomicBool>) -> Fin {
        let (envoi, reponses) = mpsc::channel::<(f64, Reponse)>();
        let mut pouls = Battement::default();
        let mut tour = Tour::Inconnu;
        loop {
            if self.signaux.arrete() {
                coupee.store(true, Ordering::SeqCst);
                drop(envoi);
                self.partir(canal.as_mut(), &reponses, tour);
                return Fin::Partie;
            }
            let presse = self.signaux.prendre_la_presse();
            let envoye = rendre(canal.as_mut(), &reponses, &self.partage.guichet)
                .and_then(|()| self.prendre_si_voulue(canal.as_mut(), tour))
                .and_then(|()| pouls.battre(canal.as_mut(), presse, "le serveur ne répond plus"));
            if envoye.is_err() {
                // Le relais a pu fermer en disant pourquoi : ce mot est encore à lire.
                while let Ok(Some(_)) = canal.recevoir(ECOUTE) {}
            }
            let recu = match envoye.and_then(|()| canal.recevoir(ECOUTE)) {
                Ok(recu) => recu,
                Err(_) if canal.ferme_par() == Some(REMPLACEE) => {
                    return Fin::PourDeBon(Tour::Prise)
                }
                Err(e) => return Fin::Coupee(e),
            };
            let Some(m) = recu.filter(|m| !pouls.pong(m)) else {
                continue;
            };
            if let Some(dit) = qui_repond(&m) {
                tour = dit;
                self.dire(tour);
                continue;
            }
            let Some(requete) = Requete::lire(&m) else {
                continue;
            };
            match tour {
                Tour::Inconnu => return Fin::PourDeBon(Tour::RelaisDAvant),
                Tour::Ici => repondre_a_part(requete, &self.partage, &envoi, coupee),
                _ => {
                    let _ = envoi.send((requete.n, Reponse::fermee()));
                }
            }
        }
    }

    fn prendre_si_voulue(&self, canal: &mut dyn Canal, tour: Tour) -> Result<(), String> {
        match tour {
            Tour::Ailleurs { .. } if self.voulu.swap(false, Ordering::SeqCst) => {
                canal.envoyer(&Json::objet([("t", Json::from("prendre"))]).ecrire())
            }
            _ => Ok(()),
        }
    }

    /// **On s'en va.** Rien de neuf ne commence ; les réponses déjà faites partent, puis la porte se rend si la salle a tout.
    fn partir(&self, canal: &mut dyn Canal, reponses: &mpsc::Receiver<(f64, Reponse)>, tour: Tour) {
        let debut = Instant::now();
        let reste = || DEPART.saturating_sub(debut.elapsed());
        // La file se coupe quand la dernière demande a répondu.
        while let Ok((n, reponse)) = reponses.recv_timeout(reste()) {
            let dite = reponse.laisser_partir(&self.partage.guichet).ecrire(n);
            if canal.envoyer(&dite).is_err() {
                return;
            }
        }
        if tour == Tour::Ici && self.en_route.tout_arrive(reste()) {
            let rendue = Json::objet([("t", Json::from("rendre"))]).ecrire();
            let _ = canal.envoyer(&rendue);
        }
    }
}

/// Le mot `porte` du relais ; rien, si c'est autre chose.
fn qui_repond(m: &str) -> Option<Tour> {
    let j = Json::lire(m).ok()?;
    if j.get("t").and_then(Json::as_str) != Some("porte") {
        return None;
    }
    let vrai = |c: &str| j.get(c).and_then(Json::as_bool) == Some(true);
    Some(match vrai("sert") {
        true => Tour::Ici,
        false => Tour::Ailleurs {
            present: vrai("present"),
        },
    })
}

#[cfg(test)]
mod tests;
