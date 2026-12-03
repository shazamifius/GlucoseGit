//! **Le tiroir ARBRE** (fiche 235 ; la « Hiérarchie » de PureRef, PUREREF § 2) : les membranes et
//! ce qu'elles contiennent, en liste indentée, dans l'ordre de lecture. Une lecture du tableau
//! (`Store::arbre`) : le tiroir ne tient aucun état du document. Un clic sur une ligne choisit
//! son nœud et la vue le cadre.
//!
//! # Une seule géométrie (L4)
//!
//! La liste est lue **une fois** par changement du document ([`ArbreUi::lire`], à chaque tour de
//! la boucle) : relire le tableau à chaque image coûterait, sur un grand document, bien plus que
//! le tiroir ne vaut. La mise en page, le dessin et le clic comptent les mêmes lignes.

use super::WidgetRect;
use crate::params::{Pointer, ScaledRect};
use glucose_core::store::arbre::LigneArbre;
use glucose_core::store::Store;

pub mod paint;

pub const LARGEUR: f32 = 300.0;
const MARGE: f32 = 12.0;
/// Le haut de la liste, sous le titre.
const HAUT: f32 = 34.0;
/// La hauteur d'une ligne.
pub const LIGNE: f32 = 17.0;
/// Le retrait d'un niveau.
pub const RETRAIT: f32 = 12.0;
const PIED: f32 = 10.0;
/// Le plus de lignes que le tiroir porte : au-delà, il dit combien il en tait. Un tableau de
/// plusieurs milliers de nœuds n'est pas une liste qu'on lit ; la recherche (`Ctrl+F`) est là.
pub const MAX_LIGNES: usize = 400;

/// **L'état du tiroir** : la liste lue, et pour quel document.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArbreUi {
    pub lignes: Vec<LigneArbre>,
    pour: Option<(u64, String)>,
}

impl ArbreUi {
    /// **Relit l'arbre** si le document ou le tableau ont changé depuis la dernière lecture.
    /// Rend vrai s'il a relu.
    pub fn lire(&mut self, store: &Store) -> bool {
        let cle = (store.version, store.project.active_board_id.clone());
        if self.pour.as_ref() == Some(&cle) {
            return false;
        }
        self.lignes = store.arbre(&cle.1);
        self.pour = Some(cle);
        true
    }

    /// Combien de lignes sont montrées, et combien sont tues.
    pub fn montrees(&self) -> (usize, usize) {
        let n = self.lignes.len().min(MAX_LIGNES);
        (n, self.lignes.len() - n)
    }
}

/// La géométrie du tiroir — la seule, lue par le dessin et par le clic.
#[derive(Debug, Clone, PartialEq)]
pub struct ArbreLayout {
    /// Le rectangle de chaque ligne montrée, dans l'ordre de la liste.
    pub lignes: Vec<WidgetRect>,
    /// Où dire les lignes tues, quand il y en a.
    pub reste: (f32, f32),
}

pub fn layout_arbre_panel(frame: ScaledRect, ui: &ArbreUi) -> ArbreLayout {
    let s = crate::theme::clamp_ui_scale(frame.scale);
    let (x, w) = (frame.x + MARGE * s, frame.w - 2.0 * MARGE * s);
    let (n, _) = ui.montrees();
    let haut = frame.y + HAUT * s;
    let lignes = (0..n)
        .map(|k| WidgetRect::new(x, haut + k as f32 * LIGNE * s, w, LIGNE * s))
        .collect();
    ArbreLayout {
        lignes,
        reste: (x, haut + n as f32 * LIGNE * s + 4.0 * s),
    }
}

/// **La hauteur du tiroir** (TIROIR-2), sans sa poignée.
pub fn hauteur_naturelle(ui: &ArbreUi, largeur: f32, s: f32) -> f32 {
    let cadre = ScaledRect {
        x: 0.0,
        y: 0.0,
        w: largeur,
        h: 0.0,
        scale: s,
    };
    let s = crate::theme::clamp_ui_scale(s);
    let (_, tues) = ui.montrees();
    let reste = if tues > 0 { LIGNE } else { 0.0 };
    layout_arbre_panel(cadre, ui).reste.1 + (reste + PIED) * s - 4.0 * s
}

/// Ce qu'un clic dans le tiroir demande : voir ce nœud.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArbreIntent {
    Voir(LigneArbre),
}

pub fn click_arbre_panel(
    ui: &ArbreUi,
    layout: &ArbreLayout,
    pointer: Pointer,
) -> Option<ArbreIntent> {
    let k = layout
        .lignes
        .iter()
        .position(|r| r.contains(pointer.x, pointer.y))?;
    ui.lignes.get(k).cloned().map(ArbreIntent::Voir)
}

#[cfg(test)]
mod tests;
