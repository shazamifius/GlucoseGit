//! **Les nœuds poussés se voient à leur place vue** (🐞 57, fiche 292) : pour chaque image, la
//! liste des annotations dont la place vue n'est pas la vraie, que [`ViewPass::vues`] donne à
//! toute la peinture. Le document n'est jamais touché : on copie l'annotation, on la décale.

use super::Renderer;
use glucose_core::types::Annotation;

impl Renderer {
    /// **Les annotations qui glissent**, copiées à leur place vue, triées par indice dans les
    /// annotations du tableau (et non par rang). On part de ceux qui glissent, non de ce qui se
    /// voit : une flèche visible peut viser une carte qui glisse hors de l'écran, et lit sa place
    /// vue. Vide — sans rien parcourir — quand rien ne glisse ou quand l'horloge n'est pas posée
    /// (export, épreuves : tout se voit alors à sa place vraie).
    pub(super) fn vues_en_glissade(
        &self,
        store: &glucose_core::store::Store,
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
        let mut vues: Vec<(u32, Annotation)> = self
            .glissements
            .ids()
            .filter_map(|id| {
                let (dx, dy) = self.glissements.decalage(id, ms);
                if dx == 0.0 && dy == 0.0 {
                    return None;
                }
                let i =
                    (self.spatial_hash.rang_de(id)? as usize).checked_sub(board.images.len())?;
                let ann = board.annotations.get(i).filter(|a| a.id() == id)?;
                let mut vue = ann.clone();
                vue.translate(dx, dy);
                Some((i as u32, vue))
            })
            .collect();
        vues.sort_by_key(|v| v.0);
        vues
    }
}
