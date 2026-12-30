//! **Une porte fermée le reste** (🐞 467) : la fermeture s'écrit sur le disque, et c'est lui qui dit au lancement suivant s'il
//! faut rouvrir. S'il refuse (plein, en lecture seule), la porte est bien fermée, mais elle se rouvrirait seule : Glucose le dit,
//! et réessaie tant qu'il est ouvert, puis en partant.

use crate::agents::publique::accords;
use crate::app::GlucoseApp;
use std::time::{Duration, Instant};

const REFUSEE: &str = "La porte aux IA est fermée, mais le disque refuse de le retenir : elle se rouvrirait au prochain lancement. \
                   Glucose réessaie tant qu'il est ouvert.";

/// Ce qui répond au premier message, une fois l'écriture passée.
const RETENUE: &str = "La porte aux IA restera fermée : le disque l'a retenu.";

/// Une fermeture qui n'est pas encore sur le disque.
#[derive(Debug)]
pub(crate) struct AEcrire {
    essayee: Instant,
}

impl GlucoseApp {
    /// **Ferme la porte** : le lien s'arrête, plus rien n'entre ; les IA gardent leur place, et
    /// la retrouvent à la prochaine ouverture.
    pub(super) fn fermer_la_porte_publique(&mut self) {
        let Some(l) = self.lancement.agents.publique.take() else {
            return;
        };
        crate::plateforme::garde::rendre();
        if let Err(e) = l.fermeture().fermer() {
            crate::dire_erreur!("[Glucose] porte publique : {e}");
            self.dire_la_fermeture(REFUSEE);
            self.lancement.agents.porte_a_fermer = Some(AEcrire {
                essayee: Instant::now(),
            });
        }
        // Collaborer reste allumé tant qu'un canevas est partagé.
        self.ui.porte_ouverte = self.lancement.agents.partage.is_some();
    }

    /// **La fermeture que le disque a refusée se réécrit**, si le dernier essai est assez vieux. Sur ce que le fichier dit
    /// maintenant : une IA retirée depuis ne revient pas.
    pub(crate) fn reecrire_la_fermeture(&mut self, attente: Duration) {
        let agents = &mut self.lancement.agents;
        let Some(a_ecrire) = agents.porte_a_fermer.as_mut() else {
            return;
        };
        if a_ecrire.essayee.elapsed() < attente {
            return;
        }
        a_ecrire.essayee = Instant::now();
        let fichier = &self.disque.porte_publique;
        let ecrite = accords::charger(fichier).and_then(|mut etat| {
            etat.ouverte = false;
            accords::enregistrer(fichier, &etat)
        });
        match ecrite {
            Ok(()) => {
                agents.porte_a_fermer = None;
                self.dire_la_fermeture(RETENUE);
            }
            Err(e) => crate::dire_erreur!("[Glucose] porte publique : {e}"),
        }
    }

    /// Ce que le disque a fait de la fermeture : refusée, puis retenue, au même endroit.
    fn dire_la_fermeture(&mut self, dit: &str) {
        self.ui.show_toast_a_lire(dit);
    }
}
