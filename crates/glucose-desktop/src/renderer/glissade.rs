//! **Les nœuds poussés se voient à leur place vue** (🐞 57, fiche 292) : pour chaque image, la
//! liste des annotations dont la place vue n'est pas la vraie, que [`ViewPass::vues`] donne à
//! toute la peinture. Le document n'est jamais touché : on copie l'annotation, on la décale.

use super::Renderer;
use glucose_core::types::Annotation;

impl Renderer {
    /// **Les annotations visibles qui glissent**, copiées à leur place vue, triées par indice dans les annotations du tableau (et non par rang).
    /// Vide — sans rien parcourir — quand rien ne glisse ou quand l'horloge n'est pas posée
    /// (export, épreuves : tout se voit alors à sa place vraie).
    pub(super) fn vues_en_glissade(
        &self,
        store: &glucose_core::store::Store,
        rangs: &[u32],
    ) -> Vec<(u32, Annotation)> {
        let Some(ms) = self.horloge_ms else {
            return Vec::new();
        };
        let Some(board) = store
            .active_board()
            .filter(|_| !self.glissements.est_vide())
        else {
            return Vec::new();
        };
        glucose_core::quadtree::Visibles::nouvelles(rangs, board)
            .annotations_indexees()
            .filter_map(|(i, ann)| {
                let (dx, dy) = self.glissements.decalage(ann.id(), ms);
                (dx != 0.0 || dy != 0.0).then(|| {
                    let mut vue = ann.clone();
                    vue.translate(dx, dy);
                    (i, vue)
                })
            })
            .collect()
    }
}
