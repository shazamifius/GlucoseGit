//! **Ce qu'on a partagé, jusqu'à ce que le document l'ait écrit** (🐞 554). Le pourquoi et les entrées sont dans
//! [`crate::plateforme::accueil`] ; ici, on dit quand une entrée a fini, et l'on reprend celles qu'un lancement d'avant a laissées.

use crate::app::GlucoseApp;
use crate::plateforme::partage::{self, Partage};
use crate::plateforme::{accueil, moisson::Depot};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

/// Les partages posés, dont le document s'écrit.
#[derive(Debug, Default)]
pub struct Posees {
    en_ecriture: Vec<(PathBuf, Receiver<Result<(), String>>)>,
    /// Le document où ce qui restait a été repris : un autre qu'on ouvre a peut-être les siens.
    pour: Option<String>,
}

/// Le numéro d'une livraison qui pose quelque chose.
fn numero(depot: &Depot) -> Option<u64> {
    match depot {
        Depot::Pose { numero, .. } | Depot::Adresse { numero, .. } => *numero,
        Depot::EnChemin { .. } | Depot::Ameliore { .. } => None,
    }
}

impl GlucoseApp {
    /// **Une livraison du pont, et l'accusé de réception de son entrée**, si elle vient d'une autre application.
    pub(crate) fn recevoir_et_accuser(&mut self, depot: Depot) {
        let Some(entree) = numero(&depot).and_then(accueil::en_route) else {
            return self.recevoir_le_depot(depot);
        };
        let avant = self.store.project.noms_des_noeuds();
        self.recevoir_le_depot(depot);
        let apres = self.store.project.noms_des_noeuds();
        let posees: Vec<String> = apres.difference(&avant).cloned().collect();
        self.accuser_reception(entree, &posees);
    }

    /// Rien de posé : l'écran a dit pourquoi, il n'y a rien à reprendre. Sinon, l'entrée attend que le document soit écrit.
    fn accuser_reception(&mut self, entree: PathBuf, posees: &[String]) {
        if posees.is_empty() {
            return accueil::effacer(&entree);
        }
        // Un document sans fichier n'écrit rien : l'entrée reste, et le lancement suivant la reprend.
        if self.disque.ecriture.is_none() {
            return;
        }
        if let Err(e) = accueil::marquer(&entree, &self.store.identite, posees) {
            crate::dire_erreur!("[Glucose] partage : sa marque ne s'écrit pas : {e}");
        }
        if let Some(ecrit) = self.garder_la_vue() {
            self.depot.accueil.en_ecriture.push((entree, ecrit));
        }
    }

    /// **À chaque tour de la boucle** : ce qui est écrit s'efface de l'accueil ; un document ouvert reprend ce qui restait.
    pub(crate) fn suivre_l_accueil(&mut self) {
        (self.depot.accueil.en_ecriture).retain(|(entree, ecrit)| match ecrit.try_recv() {
            Ok(Ok(())) => {
                accueil::effacer(entree);
                false
            }
            Err(TryRecvError::Empty) => true,
            // Le disque refuse : le lancement suivant verra s'il y est.
            Ok(Err(_)) | Err(TryRecvError::Disconnected) => false,
        });
        self.ce_qui_restait()
            .into_iter()
            .for_each(partage::recevoir);
    }

    /// **Ce qu'un lancement d'avant n'a pas fini**, une fois par document ouvert.
    pub(crate) fn ce_qui_restait(&mut self) -> Vec<Partage> {
        let ici = self.store.identite.clone();
        if self.depot.accueil.pour.replace(ici.clone()).as_ref() == Some(&ici) {
            return Vec::new();
        }
        accueil::reprendre(|document, noeuds| {
            (document == ici).then(|| noeuds.iter().any(|n| self.store.id_exists(n)))
        })
    }
}
