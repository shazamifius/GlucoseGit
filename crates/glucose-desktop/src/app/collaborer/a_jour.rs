//! **Ce canevas est-il à jour de sa salle ?** La porte de ses IA ne répond qu'alors (PORTE-CANEVAS-1).

use super::GlucoseApp;
use crate::agents::publique::lien::EtatDuLien;

impl GlucoseApp {
    /// Oui quand la salle a tout donné, que ce qu'elle a donné est posé, et qu'on lui est relié. On n'est dedans qu'une fois la base
    /// adoptée, ou le retour entièrement fondu : les deux se font d'un bloc, sur ce fil.
    pub fn canevas_a_jour(&self) -> bool {
        (self.lancement.agents.partage.as_ref()).is_some_and(|cp| {
            cp.a_tout_donne && !cp.entree.attend() && cp.lien.etat() == EtatDuLien::Relie
        })
    }
}
