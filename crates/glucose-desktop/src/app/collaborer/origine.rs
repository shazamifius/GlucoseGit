//! **Quelle salle** (🐞 44) : un même code mène à une autre histoire sur un autre serveur, ou dans une
//! salle effacée puis remplie. La salle se nomme par la lettre de sa base. Revenir dans une salle
//! qu'on n'a pas connue, c'est fondre sans passé commun — sinon l'appareil resté en arrière
//! effacerait ce que l'autre y a mis.

use super::{reprise, Entree};
use crate::app::GlucoseApp;
use glucose_core::store::journal::par_propriete::Lecture;
use glucose_core::store::journal::partage::GestePartage;
use glucose_core::store::journal::Main;
use glucose_core::store::Arrivee;

impl GlucoseApp {
    /// **La salle trouvée est-elle celle qu'on a connue ?** Elle devient la nôtre ; si c'en est une
    /// autre, la borne repart de zéro — et son nom ne se retiendra qu'une fois la fusion sûre au
    /// disque (la borne qui monte).
    pub(super) fn reconnaitre_la_salle(&mut self, connue: &str, trouvee: &str) -> bool {
        let commun = !connue.is_empty() && connue == trouvee;
        if let Some(cp) = self.lancement.agents.partage.as_mut() {
            if !commun {
                cp.borne = reprise::Borne::default();
            }
            cp.salle = trouvee.to_string();
        }
        commun
    }

    /// **Une base numérotée, une fois dedans — ou à peine partagé** : la sienne qui revient se
    /// confirme comme un geste vide, et nomme la salle. Celui qui partage la nomme aussi : sans
    /// elle, son premier retour (une relance) se faisait sans passé commun — tout nœud changé
    /// ailleurs entre-temps dit en conflit et posé en double, rien de retiré (fiche 367). **Si l'on remplissait une salle vide et qu'une autre base y est arrivée d'abord** (deux
    /// appareils revenus ensemble), la salle est à l'autre : on y revient, sans passé commun.
    pub(super) fn une_base_numerotee(&mut self, n: u64, id: String, main: Main, marque: &str) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if matches!(cp.entree, Entree::Dedans | Entree::Partage) && cp.salle.is_empty() {
            if cp.remplit && cp.marque != marque {
                let code = cp.code.clone();
                self.lancement.agents.partage = None;
                self.store.quitter_le_partage();
                crate::dire!("[Glucose] canevas partagé : un autre a rempli la salle d'abord");
                self.revenir_par_le_code(code, (0, Lecture::ParChamp), String::new());
                return;
            }
            cp.salle.clone_from(&id);
        }
        let geste = GestePartage::default();
        self.store.recevoir(Arrivee { n, id, main, geste });
    }
}
