//! **Les grandes boîtes** (fiche 230, bulle 32) : une boîte qui couvre des milliers de cellules
//! ne s'écrit pas dans la grille, et une requête qui en couvre autant ne la parcourt pas.
//!
//! Une flèche tendue entre deux nœuds très éloignés, un nœud posé à 10¹² par un outil d'IA : la
//! boîte couvre des milliards de cellules, et la grille y écrivait une entrée par cellule (le
//! singe a vu 8,8 Go d'un coup). Elles vont donc dans une courte liste, `grands`, relue à
//! chaque requête ; et une requête aussi grande parcourt les cellules **occupées**, jamais
//! la plage de cellules. Le coût suit ce que le document contient, pas la distance.

use super::{NodeIdx, SpatialHash};
use std::sync::atomic::Ordering::Relaxed;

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
    /// **Ses cases, lues depuis leur compte** ([`Self::nombre`]) : le parcours ne fait jamais un
    /// tour de plus qu'il n'y a de cases (🐞 178). Il parcourait colonne par colonne, puis la
    /// colonne : une boîte sans hauteur et démesurément large (`max_ci` à `i32::MAX`) faisait
    /// 2³¹ tours pour ne rien rendre, quand le compte disait 0 case. Une seule loi, maintenant.
    pub(super) fn cells(&self) -> impl Iterator<Item = (i32, i32)> {
        let (min_ci, min_cj) = (i64::from(self.min_ci), i64::from(self.min_cj));
        let hauteur = self.hauteur().max(1);
        // Une case de la plage tient toujours dans un `i32` : ses bornes en sont.
        (0..self.nombre())
            .map(move |k| ((min_ci + k / hauteur) as i32, (min_cj + k % hauteur) as i32))
    }

    /// Combien de colonnes, et combien de lignes (en 64 bits : l'étendue d'un `i32` ne tient pas
    /// dans un `i32` ; zéro pour une plage renversée).
    fn largeur(&self) -> i64 {
        (i64::from(self.max_ci) - i64::from(self.min_ci) + 1).max(0)
    }

    fn hauteur(&self) -> i64 {
        (i64::from(self.max_cj) - i64::from(self.min_cj) + 1).max(0)
    }

    /// Combien de cases : la loi que le parcours, la règle des grandes boîtes et les recoupes
    /// lisent toutes.
    fn nombre(&self) -> i64 {
        self.largeur().saturating_mul(self.hauteur())
    }

    pub(super) fn grande(&self) -> bool {
        self.nombre() > CELLULES_MAX
    }

    fn contient(&self, (ci, cj): (i32, i32)) -> bool {
        (self.min_ci..=self.max_ci).contains(&ci) && (self.min_cj..=self.max_cj).contains(&cj)
    }

    /// Deux plages ont-elles une case en commun ? Jamais si l'une est vide.
    fn recoupe(&self, autre: &CellRange) -> bool {
        self.nombre() > 0
            && autre.nombre() > 0
            && self.min_ci <= autre.max_ci
            && autre.min_ci <= self.max_ci
            && self.min_cj <= autre.max_cj
            && autre.min_cj <= self.max_cj
    }
}

impl SpatialHash {
    /// **Les tours de parcours de cases depuis la création** (🐞 178) : ce que chaque parcours
    /// annonce faire avant de le faire, additionné. Un parcours qui ne sait pas le dire compte
    /// pour l'infini.
    pub fn tours_du_parcours(&self) -> u64 {
        self.tours.load(Relaxed)
    }

    /// **Le plus long parcours annoncé depuis la création** (la nuit, fiche 411). Une boîte
    /// qui couvre plus de [`Self::PARCOURS_ADMIS`] cases est grande, et ne se parcourt pas : le
    /// fuzz du dessin vérifie à chaque image que la loi tient, sans durée ni seuil choisi.
    pub fn plus_long_parcours(&self) -> u64 {
        self.plus_long.load(Relaxed)
    }

    /// Le plus long parcours que la loi des grandes boîtes admet.
    pub const PARCOURS_ADMIS: u64 = CELLULES_MAX as u64;

    /// **Les cases de cette plage, leur parcours compté** (🐞 178) : le nombre de tours qu'il
    /// annonce s'ajoute à [`SpatialHash::tours_du_parcours`] avant le premier tour.
    pub(super) fn parcourir(&self, plage: CellRange) -> impl Iterator<Item = (i32, i32)> + use<> {
        let cases = plage.cells();
        let annonce = cases.size_hint().1.map_or(u64::MAX, |n| n as u64);
        // Lire puis écrire, et non `fetch_add` : l'annonce d'un parcours sans fin (`u64::MAX`) doit
        // saturer, pas faire le tour. Deux requêtes simultanées peuvent perdre une annonce : c'est
        // un compte d'épreuve, que les épreuves lisent sur un seul fil.
        self.tours
            .store(self.tours.load(Relaxed).saturating_add(annonce), Relaxed);
        self.plus_long.fetch_max(annonce, Relaxed);
        cases
    }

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
            for cellule in self.parcourir(plage) {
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
