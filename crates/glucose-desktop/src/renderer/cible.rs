//! **Le tableau d'un rendu** (fiche 277, chantier B) : la bande des rideaux a son propre rendu,
//! sur le tableau de l'autre espace ; le rendu de la scène dessine l'actif.

use super::Renderer;
use glucose_core::{store::Store, types::Board};

impl Renderer {
    /// Celui qu'on lui a désigné, sinon l'actif du document.
    pub fn cible<'a>(&self, store: &'a Store) -> Option<&'a Board> {
        match &self.tableau_cible {
            Some(id) => store.board(id),
            None => store.active_board(),
        }
    }
}
