//! **🐞 92 — une seule loi du cadre, pour la main comme pour la porte** (fiche 315).
//!
//! Un agent qui pose « dans » une membrane y trouve sa marge : la loi du cadre (GROUPER-1,
//! [`Store::cadre_autour`]) — un écart de chaque côté et dessous, la place du titre au-dessus. La
//! main, elle, lâchait un texte contre le bord gauche ou haut d'une membrane classique : il y
//! restait collé, sur le titre ou contre le trait. Désormais, au lâcher :
//!
//! * **À gauche et en haut, ce qu'on lâche glisse dedans** jusqu'à la marge. Ces deux bords ne
//!   bougent pas : la loi des membranes qui grandissent (TEXT-FIT-2, fiche 124) ne touche « ni le
//!   titre, ni les côtés », et la poussée ne va que vers le bas et la droite (fiche 145) — grandir
//!   à gauche recouvrirait le voisin qu'aucune loi ne pousse.
//! * **À droite et en bas, la membrane grandit** jusqu'à la marge, et pousse ce qu'elle rencontre :
//!   la loi de l'étirée (fiche 278), désormais celle de toute membrane qui reçoit
//!   ([`Store::contenir`]).
//!
//! La marge est celle de son mode ([`marge_du_cadre`]) : la classique, celle du cadre (l'écart,
//! le titre) ; l'étirée, la sienne (`STRETCH_PADDING`, le coin d'où se réduit une minimisée). Une
//! minimisée n'en a pas : son contenu vit réduit.

use super::agents::{ECART, TITRE_DE_MEMBRANE};
use super::grouper::{boite_du_groupe, membrane_de, racines};
use super::Store;
use crate::geometry::Rect;
use crate::membrane_space::STRETCH_PADDING;
use crate::types::{Annotation, MembraneMode};

/// **La marge du cadre d'une membrane**, `(gauche, haut, droite, bas)`, par son mode ; aucune pour
/// une minimisée.
pub(crate) fn marge_du_cadre(mode: MembraneMode) -> Option<(f64, f64, f64, f64)> {
    match mode {
        MembraneMode::Classic => Some((ECART, TITRE_DE_MEMBRANE, ECART, ECART)),
        MembraneMode::Stretched => Some((
            STRETCH_PADDING,
            STRETCH_PADDING,
            STRETCH_PADDING,
            STRETCH_PADDING,
        )),
        MembraneMode::Minimized => None,
    }
}

impl Store {
    /// **La marge et la boîte de cette membrane**, si elle en a une.
    pub(super) fn cadre_et_marge(
        &self,
        board_id: &str,
        membrane: &str,
    ) -> Option<(Rect, (f64, f64, f64, f64))> {
        let b = self.project.boards.iter().find(|b| b.id == board_id)?;
        let a = b.annotation(membrane)?;
        let Annotation::Membrane { mode, .. } = a else {
            return None;
        };
        Some((a.rect()?, marge_du_cadre(*mode)?))
    }

    /// **La sélection lâchée glisse dans la marge de sa membrane**, à gauche et en haut (🐞 92) : le
    /// vecteur qui l'y met, appliqué dans le geste ouvert — le même `Ctrl+Z` que le lâcher. Rien si
    /// ses racines n'ont pas toutes la même membrane, ou si elle tient déjà dans la marge.
    pub fn cadrer_la_selection(&mut self, board_id: &str) -> bool {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return false;
        };
        let choisis: Vec<String> = (self.selected_annotation_ids.iter())
            .chain(&self.selected_image_ids)
            .cloned()
            .collect();
        let racines = racines(b, &choisis);
        let Some((premiere, autres)) = racines.split_first() else {
            return false;
        };
        let Some(m) = membrane_de(b, premiere).map(str::to_string) else {
            return false;
        };
        if autres.iter().any(|r| membrane_de(b, r) != Some(m.as_str())) {
            return false;
        }
        let (Some(boite), Some((cadre, (gauche, haut, _, _)))) = (
            boite_du_groupe(b, &racines),
            self.cadre_et_marge(board_id, &m),
        ) else {
            return false;
        };
        let dx = (cadre.left + gauche - boite.left).max(0.0);
        let dy = (cadre.top + haut - boite.top).max(0.0);
        if dx == 0.0 && dy == 0.0 {
            return false;
        }
        self.move_selected(board_id, dx, dy);
        true
    }
}

#[cfg(test)]
mod tests;
