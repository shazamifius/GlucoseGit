//! **DEPLACER-4 — rester où l'on est ne bouge personne** (🐞 375, fiche 596).
//!
//! Une IA qui range redit la place de tout le monde, celle de ce qui ne bouge pas comprise. Or un tableau porte souvent un
//! désordre d'avant : le titre d'une très grande membrane monte de plusieurs centaines d'unités ([`crate::membrane_titre`]),
//! sur sa voisine ou dans la marge de sa mère. Sa propre place passait alors pour prise, et `revue-code` descendait de 3 712
//! points avec tout ce qu'elle portait, parce qu'on lui avait demandé de rester là.
//!
//! **On ne juge que ce que l'appel change** : ce qu'un nœud recouvrait déjà ne le chasse pas de chez lui, et un cadre ne
//! grandit pas pour ce qui y débordait déjà autant.

use super::place::Place;
use super::Refus;
use crate::geometry::Rect;
use crate::membrane_space::MARGE_DE_MEMBRANE;
use crate::store::Store;

/// De combien `vue` déborde de la marge de `cadre`, à gauche, en haut, à droite et en bas ; négatif, elle y tient.
fn debords(vue: Rect, cadre: Rect) -> [f64; 4] {
    [
        cadre.left + MARGE_DE_MEMBRANE - vue.left,
        cadre.top + MARGE_DE_MEMBRANE - vue.top,
        vue.right() + MARGE_DE_MEMBRANE - cadre.right(),
        vue.bottom() + MARGE_DE_MEMBRANE - cadre.bottom(),
    ]
}

/// `vue`, sans ce qu'elle débordait `deja` de ce cadre : ce qu'il a encore à tenir.
fn sans_debord(vue: Rect, cadre: Rect, deja: [f64; 4]) -> Rect {
    let de_trop = debords(vue, cadre);
    let [g, h, d, b] = std::array::from_fn(|k| match de_trop[k] <= deja[k] + 0.01 {
        true => de_trop[k].max(0.0),
        false => 0.0,
    });
    Rect::new(
        vue.left + g,
        vue.top + h,
        (vue.width - g - d).max(0.0),
        (vue.height - h - b).max(0.0),
    )
}

impl Store {
    /// **Il reste là, si c'est ce qu'on lui demande.** Le nœud est la sélection. Aucune réponse : il part, et sa place se
    /// cherche.
    pub(super) fn rester(
        &mut self,
        board_id: &str,
        id: &str,
        (x, y): (f64, f64),
    ) -> Result<Option<Place>, Refus> {
        let la = self.boite_a_deplacer(board_id, id)?;
        // Une IA redit une place arrondie.
        if (x - la.left).abs() >= 0.5 || (y - la.top).abs() >= 0.5 {
            return Ok(None);
        }
        let chez = self.maison_de(board_id, id);
        self.rattacher_la_selection(board_id);
        Ok((self.maison_de(board_id, id) == chez).then_some(Place {
            x: la.left,
            y: la.top,
            libre: true,
        }))
    }

    /// **Le cadre `voulue` d'une membrane qui reste où elle est**, agrandi pour ce qu'il ne tiendrait plus
    /// ([`cadre_tenu`](Self::cadre_tenu)) — jamais pour ce qui en débordait déjà : sa seule hauteur demandée ne fait pas monter
    /// son bord du haut.
    pub fn cadre_tenu_sur_place(
        &self,
        board_id: &str,
        membrane: &str,
        voulue: Rect,
    ) -> Result<Rect, Refus> {
        let Ok(cadre) = self.boite_d_un_noeud(board_id, membrane) else {
            return self.cadre_tenu(board_id, membrane, voulue);
        };
        if self.est_minimisee(board_id, membrane) {
            return Ok(voulue);
        }
        let tenus = (self.reperes(board_id)?.into_iter())
            .filter(|d| d.membrane == Some(membrane))
            .map(|d| sans_debord(d.vue(), voulue, debords(d.vue(), cadre)));
        Ok(tenus.fold(voulue, |c, vue| c.union(Store::cadre_autour(vue))))
    }
}

#[cfg(test)]
#[path = "rester_tests.rs"]
mod tests;
