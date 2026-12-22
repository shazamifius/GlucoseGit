//! **L'index range les textes à la boîte qu'ils montrent** (🐞 215, fiche 458).
//!
//! Un texte peut montrer plus que sa boîte enregistrée ([`super::defile`]). L'index rangeait
//! l'enregistrée : la partie qui dépasse n'aimantait pas, n'arrêtait pas une flèche, et le texte
//! disparaissait quand elle seule restait à l'écran.
//!
//! L'ouverture a déjà mesuré tous les textes (`ajuster_les_cartes`, 🐞 206) et chaque mesure est
//! retenue ([`super::MisesEnPage::besoin`]) : seul un texte neuf, ou changé, se met en page ici.

use glucose_core::store::pousser::hauteur_montree;
use glucose_core::types::{Annotation, Board};

use crate::renderer::Renderer;

impl Renderer {
    /// **Range le tableau dans l'index**, chaque texte à la hauteur qu'il montre.
    pub(in crate::renderer) fn ranger_aux_boites_montrees(&mut self, board: &Board) {
        self.defilement.poser_les_murs(board);
        let (murs, memoire) = (self.defilement.murs(), &self.mises_en_page);
        let polices = (&self.typography, &self.math);
        self.spatial_hash.index_board_montre(board, &mut |ann| {
            let Annotation::Text { id, text, .. } = ann else {
                return None;
            };
            let ecrite = ann.rect()?;
            let besoin = memoire.besoin(polices, id, text, ecrite.width);
            // La plupart tiennent : les murs ne se regardent que pour ceux qui dépassent.
            (besoin > ecrite.height).then(|| hauteur_montree(ecrite, besoin, murs))
        });
    }
}

#[cfg(test)]
#[path = "hauteurs_tests.rs"]
mod tests;
