//! **MCP-MINIMISEE-1 — les cadres d'un tableau, pour une IA** (🐞 231, fiche 484).
//!
//! Une membrane minimisée ne déplace pas ce qu'elle porte : elle le montre plus petit, dans sa boîte. Les places d'un tableau
//! se disent donc dans plusieurs **cadres** : le monde, et le dedans de chaque minimisée. Deux boîtes ne se comparent que
//! dans le même. Comparées d'un cadre à l'autre, un nœud bien rangé paraissait sorti de sa membrane, et un coin vide du
//! monde paraissait occupé.

use crate::geometry::Rect;
use crate::membrane_reduite::{carte_des_reductions, CarteDesReductions};
use crate::types::Board;

/// Le monde (`None`), ou le dedans de la minimisée de ce rang.
pub(super) type Cadre = Option<u32>;

/// **Les cadres d'un tableau**, vu du dehors : où l'humain est entré n'y change rien.
pub(super) struct Cadres(Option<CarteDesReductions>);

impl Cadres {
    pub(super) fn de(board: &Board) -> Self {
        Self(carte_des_reductions(board, None))
    }

    /// Le cadre où ce nœud a sa place.
    pub(super) fn du_noeud(&self, id: &str) -> Cadre {
        self.0.as_ref()?.par_id.get(id).copied()
    }

    /// Le même, par son rang de présentation : sans chercher son nom, quand on les lit tous.
    pub(super) fn du_rang(&self, rang: u32) -> Cadre {
        self.0.as_ref()?.cadre_du_rang(rang)
    }

    /// Le cadre de ce que cette membrane porte : le sien, ou son dedans si elle est minimisée.
    pub(super) fn du_contenu(&self, membrane: &str) -> Cadre {
        self.dedans(membrane).or_else(|| self.du_noeud(membrane))
    }

    /// Le dedans de cette membrane, si elle est minimisée.
    fn dedans(&self, membrane: &str) -> Cadre {
        let reductions = &self.0.as_ref()?.reductions;
        let rang = reductions.iter().position(|r| r.membrane == membrane)?;
        Some(rang as u32)
    }

    /// **Elle montre son contenu plus petit** : minimisée, et trop étroite pour lui.
    pub(super) fn reduit(&self, membrane: &str) -> bool {
        self.minimisee(self.dedans(membrane))
            .is_some_and(|r| r.k < 1.0)
    }

    /// La minimisée dont ce cadre est le dedans.
    pub(super) fn membrane(&self, cadre: Cadre) -> Option<&str> {
        self.minimisee(cadre).map(|r| r.membrane.as_str())
    }

    fn minimisee(&self, cadre: Cadre) -> Option<&crate::membrane_reduite::Reduction> {
        self.0.as_ref()?.reductions.get(cadre? as usize)
    }

    /// La boîte `r` du nœud `id`, vue de ce cadre.
    pub(super) fn vue_de(&self, cadre: Cadre, id: &str, r: Rect) -> Rect {
        self.0.as_ref().map_or(r, |c| c.vue_depuis(cadre, id, r))
    }

    /// Le monde, puis le dedans de chaque minimisée.
    pub(super) fn tous(&self) -> impl Iterator<Item = Cadre> {
        let n = self.0.as_ref().map_or(0, |c| c.reductions.len() as u32);
        std::iter::once(None).chain((0..n).map(Some))
    }
}

#[cfg(test)]
#[path = "cadres_tests.rs"]
mod tests;
