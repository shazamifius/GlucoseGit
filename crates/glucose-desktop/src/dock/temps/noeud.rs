//! **La Time Machine d'un seul nœud** (fiche 566) : l'onglet « CE NŒUD · 12 », à côté de « 42 GESTES ».
//!
//! Viser un geste parmi dix mille, sur une réglette de trois cents pixels, ne se peut pas. Un nœud, lui, en a une douzaine :
//! la réglette ne montre plus que les siens, à pas égaux, et les flèches vont de l'un à l'autre.
//!
//! **Un cran** est une place de la réglette : pour tout le document, chaque geste en est un ; pour un nœud, chacun des siens.
//! Le dernier est toujours le présent.

use super::{TempsUi, WidgetRect};
use glucose_core::store::{Rendu, RienARendre};

/// Le nœud dont l'onglet se montre.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NoeudVu {
    pub id: String,
    /// L'état que chacun de ses gestes a laissé, du plus ancien au plus récent. Vide : rien à montrer, ou pas encore compté.
    pub points: Vec<usize>,
    /// Combien de gestes de l'histoire ont été lus pour les trouver : les suivants seuls restent à lire.
    pub lus: usize,
    /// La longueur de la réglette quand on l'a compté : tant qu'elle ne change pas, il n'y a rien à recompter.
    pub pour: Option<usize>,
    /// La réglette ne montre que lui.
    pub seul: bool,
    /// Ce que le restaurer à l'état regardé ferait, et de quoi cela dépendait : l'état, puis la version du document.
    pub rendu: Option<Result<Rendu, RienARendre>>,
    pub rendu_pour: Option<(usize, u64)>,
}

/// Les deux onglets au-dessus de la réglette, quand un nœud est à montrer : tout le document, et lui.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OngletsDuNoeud {
    pub tout: WidgetRect,
    pub lui: WidgetRect,
}

impl TempsUi {
    /// Les points de la réglette, quand elle ne montre qu'un nœud.
    pub fn du_noeud(&self) -> Option<&[usize]> {
        let n = self.noeud.as_ref().filter(|n| n.seul)?;
        Some(&n.points)
    }

    /// Combien de crans séparent le début de la réglette du présent.
    pub fn crans(&self) -> usize {
        self.du_noeud().map_or(self.gestes.len(), <[usize]>::len)
    }

    /// Le point où mène ce cran.
    pub fn point_du_cran(&self, cran: usize) -> usize {
        match self.du_noeud() {
            Some(points) => points.get(cran).copied().unwrap_or(self.gestes.len()),
            None => cran.min(self.gestes.len()),
        }
    }

    /// Le cran où l'on est. Entre deux gestes du nœud, c'est le dernier passé : son état est celui qu'on voit.
    pub fn cran(&self) -> usize {
        match (self.du_noeud(), self.regarde) {
            (Some(points), Some(k)) => points.partition_point(|p| *p <= k).saturating_sub(1),
            (Some(points), None) => points.len(),
            (None, _) => self.point(),
        }
    }

    /// Le point d'à côté : un geste plus tôt, ou plus tard.
    pub fn voisin(&self, plus_tard: bool) -> usize {
        let k = self.point();
        match (self.du_noeud(), plus_tard) {
            (None, false) => k.saturating_sub(1),
            (None, true) => k + 1,
            (Some(points), false) => match points.partition_point(|p| *p < k) {
                0 => k,
                i => points[i - 1],
            },
            (Some(points), true) => self.point_du_cran(points.partition_point(|p| *p <= k)),
        }
    }
}

/// Où se posent les deux onglets, sans rien décaler : sur la ligne du compte. `None` : aucun nœud à montrer.
pub(super) fn onglets(ui: &TempsUi, (x, y): (f32, f32), s: f32) -> Option<OngletsDuNoeud> {
    let n = ui.noeud.as_ref()?;
    let onglet = |de: f32, w: f32| WidgetRect::new(x + de * s, y + 43.0 * s, w * s, 16.0 * s);
    (n.seul || !n.points.is_empty()).then(|| OngletsDuNoeud {
        tout: onglet(-4.0, 86.0),
        lui: onglet(84.0, 98.0),
    })
}

#[cfg(test)]
#[path = "noeud_tests.rs"]
mod tests;
