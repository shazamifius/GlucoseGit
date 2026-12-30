//! *(Réponse d'essai : la vraie vient de l'atelier, fiche 610, `revenir/poser.rs` ; ce fichier s'en va quand elle arrive.)*

use super::GlucoseApp;
use crate::agents::publique::lien::EtatDuLien;

impl GlucoseApp {
    /// **Ce canevas est-il à jour de sa salle ?** Non tant que le retour n'est pas posé en entier, ni sans réseau.
    pub fn canevas_a_jour(&self) -> bool {
        (self.lancement.agents.partage.as_ref()).is_some_and(|cp| {
            cp.a_tout_donne && !cp.entree.attend() && cp.lien.etat() == EtatDuLien::Relie
        })
    }
}
