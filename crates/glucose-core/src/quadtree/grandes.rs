//! **Les grandes boîtes** (fiche 230, bulle 32) : une boîte qui couvre des milliers de cellules
//! ne s'écrit pas dans la grille, et une requête qui en couvre autant ne la parcourt pas.
//!
//! Une flèche tendue entre deux nœuds très éloignés, un nœud posé à 10¹² par un outil d'IA : la
//! boîte couvre des milliards de cellules, et la grille y écrivait une entrée par cellule (le
//! singe a vu 8,8 Go d'un coup). Elles vont donc dans une courte liste, `grands`, relue à
//! chaque requête ; et une requête aussi grande parcourt les cellules **occupées**, jamais
//! la plage de cellules. Le coût suit ce que le document contient, pas la distance.

use super::{NodeIdx, SpatialHash};

/// Au-delà de ce nombre de cellules, une boîte est « grande » (64 × 64 cellules).
pub(super) const CELLULES_MAX: i64 = 4096;

/// Plage de cellules de la grille couverte par une boîte englobante.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CellRange {
    pub(super) min_ci: i32,
    pub(super) min_cj: i32,
    pub(super) max_ci: i32,
    pub(super) max_cj: i32,
}

impl CellRange {
    pub(super) fn cells(&self) -> impl Iterator<Item = (i32, i32)> {
        let (min_cj, max_cj) = (self.min_cj, self.max_cj);
        (self.min_ci..=self.max_ci).flat_map(move |ci| (min_cj..=max_cj).map(move |cj| (ci, cj)))
    }

    /// Combien de cellules (en 64 bits : l'étendue d'un `i32` ne tient pas dans un `i32`).
    fn nombre(&self) -> i64 {
        let largeur = i64::from(self.max_ci) - i64::from(self.min_ci) + 1;
        let hauteur = i64::from(self.max_cj) - i64::from(self.min_cj) + 1;
        largeur.max(0).saturating_mul(hauteur.max(0))
    }

    pub(super) fn grande(&self) -> bool {
        self.nombre() > CELLULES_MAX
    }

    fn contient(&self, (ci, cj): (i32, i32)) -> bool {
        (self.min_ci..=self.max_ci).contains(&ci) && (self.min_cj..=self.max_cj).contains(&cj)
    }

    fn recoupe(&self, autre: &CellRange) -> bool {
        self.min_ci <= autre.max_ci
            && autre.min_ci <= self.max_ci
            && self.min_cj <= autre.max_cj
            && autre.min_cj <= self.max_cj
    }
}

impl SpatialHash {
    /// Appelle `f` sur chaque groupe de nœuds que cette plage touche : les seaux de la grille,
    /// puis, un par un, les grands nœuds qui la recoupent.
    pub(super) fn pour_chaque_seau(&self, plage: CellRange, mut f: impl FnMut(&[NodeIdx])) {
        if plage.grande() {
            for (cellule, seau) in &self.grid {
                if plage.contient(*cellule) {
                    f(seau);
                }
            }
        } else {
            for cellule in plage.cells() {
                if let Some(seau) = self.grid.get(&cellule) {
                    f(seau);
                }
            }
        }
        for &idx in &self.grands {
            if self.slots[idx as usize].range.recoupe(&plage) {
                f(&[idx]);
            }
        }
    }
}
