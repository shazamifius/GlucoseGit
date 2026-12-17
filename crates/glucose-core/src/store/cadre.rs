//! **🐞 92 — une seule loi du cadre, pour la main comme pour la porte** (fiche 315).
//!
//! Un agent qui posait « dans » une membrane y trouvait une marge (le cadre de GROUPER-1) ; la main
//! lâchait un texte contre le bord gauche ou haut : il y restait collé, contre le trait. Et deux
//! marges disaient la même idée (30 et le titre 42 pour la classique, 32 pour l'étirée). Désormais
//! **une seule marge de membrane** ([`MARGE_DE_MEMBRANE`], des quatre côtés : le titre se dessine
//! au-dessus du cadre, dehors), et une seule loi pour qui pose :
//!
//! * **À gauche et en haut, ce qu'on pose glisse dedans** jusqu'à la marge ([`Store::dans_la_marge`]) :
//!   la main au lâcher ([`Store::cadrer_la_selection`]), la porte avant de chercher sa place libre.
//!   Ces deux bords ne bougent pas : la loi des membranes qui grandissent (TEXT-FIT-2, fiche 124) ne
//!   touche « ni le titre, ni les côtés », et la poussée ne va que vers le bas et la droite (fiche
//!   145) — grandir à gauche recouvrirait le voisin qu'aucune loi ne pousse.
//! * **À droite et en bas, la membrane grandit** jusqu'à la marge : en poussant ce qu'elle
//!   rencontre sous la main (la loi de l'étirée, fiche 278, [`Store::contenir`]) ; par la porte,
//!   en cherchant une place qui ne recouvre rien (PLACE-1).
//!
//! Une minimisée n'a pas de marge ([`marge_du_cadre`]) : son contenu vit réduit.

use super::grouper::{boite_du_groupe, membrane_de, racines};
use super::Store;
use crate::geometry::Rect;
use crate::membrane_space::MARGE_DE_MEMBRANE;
use crate::types::{Annotation, MembraneMode};

/// **La marge d'une membrane**, par son mode : la même pour la classique et l'étirée, des quatre
/// côtés ([`MARGE_DE_MEMBRANE`], une seule, le chef 10/12 20 h 08) ; aucune pour une minimisée.
pub(crate) fn marge_du_cadre(mode: MembraneMode) -> Option<f64> {
    (mode != MembraneMode::Minimized).then_some(MARGE_DE_MEMBRANE)
}

/// **La marge du cadre d'un nœud** : celle de son mode s'il est une membrane qui en a une.
pub(crate) fn marge_de(a: &Annotation) -> Option<f64> {
    match a {
        Annotation::Membrane { mode, .. } => marge_du_cadre(*mode),
        _ => None,
    }
}

/// **Les côtés qu'un nœud porté peut faire grandir** : la main, à droite et en bas
/// ([`Cotes::DROITE_ET_BAS`]) ; la poussée, là où il a avancé ([`Cotes::avances`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cotes {
    pub gauche: bool,
    pub haut: bool,
    pub droite: bool,
    pub bas: bool,
}

impl Cotes {
    pub const DROITE_ET_BAS: Cotes = Cotes {
        gauche: false,
        haut: false,
        droite: true,
        bas: true,
    };

    /// Les côtés où `apres` dépasse `avant` : seul ce qui avance pousse (fiche 124).
    pub fn avances(avant: Rect, apres: Rect) -> Cotes {
        Cotes {
            gauche: apres.left < avant.left,
            haut: apres.top < avant.top,
            droite: apres.right() > avant.right(),
            bas: apres.bottom() > avant.bottom(),
        }
    }
}

/// **Ce que l'œil voit d'un nœud** (🐞 93) : sa boîte, et la bande de son titre pour une membrane
/// titrée — ce sur quoi la loi du cadre se mesure.
pub fn encre_de(boite: Rect, titre: Option<&str>) -> Rect {
    crate::membrane_titre::vue(boite, crate::membrane_titre::porte_un_titre(titre))
}

/// **Le cadre que demande ce contenu** (🐞 166, la loi du cadre, une seule) : `cadre`, grandi de
/// chaque côté permis où l'encre d'un nœud porté, plus `marge`, le dépasse ; jamais plus petit. Ce
/// qui ne dépasse nulle part le rend au bit près. La main (`boite_qui_contient`), la poussée
/// (`pousser_en_ecrivant`) et le chargement (TEXT-FIT-2) passent tous par elle. `dans_la_marge`
/// n'est pas une seconde loi : c'est un autre geste — le contenu glisse au lieu que le cadre grandisse.
pub fn cadre_que_demande(
    cadre: Rect,
    marge: f64,
    portes: impl IntoIterator<Item = (Rect, Cotes)>,
) -> Rect {
    let (mut g, mut h, mut d, mut b) = (cadre.left, cadre.top, cadre.right(), cadre.bottom());
    for (encre, cotes) in portes {
        if cotes.gauche {
            g = g.min(encre.left - marge);
        }
        if cotes.haut {
            h = h.min(encre.top - marge);
        }
        if cotes.droite {
            d = d.max(encre.right() + marge);
        }
        if cotes.bas {
            b = b.max(encre.bottom() + marge);
        }
    }
    let large = g < cadre.left || d > cadre.right();
    let haute = h < cadre.top || b > cadre.bottom();
    Rect::new(
        g,
        h,
        if large { d - g } else { cadre.width },
        if haute { b - h } else { cadre.height },
    )
}

impl Store {
    /// **La marge et la boîte de cette membrane**, si elle en a une.
    pub(super) fn cadre_et_marge(&self, board_id: &str, membrane: &str) -> Option<(Rect, f64)> {
        let b = self.project.boards.iter().find(|b| b.id == board_id)?;
        let a = b.annotation(membrane)?;
        Some((a.rect()?, marge_de(a)?))
    }

    /// **Le vecteur qui met la boîte `vue` dans la marge de `membrane`**, à gauche et en haut,
    /// jamais ailleurs : nul si la membrane n'a pas de marge (minimisée, absente). `vue` est ce que
    /// l'œil voit de ce qu'on pose — sa boîte et son titre ([`crate::membrane_titre::vue`], 🐞 93).
    pub fn dans_la_marge(&self, board_id: &str, membrane: &str, vue: Rect) -> (f64, f64) {
        let Some((cadre, marge)) = self.cadre_et_marge(board_id, membrane) else {
            return (0.0, 0.0);
        };
        (
            (cadre.left + marge - vue.left).max(0.0),
            (cadre.top + marge - vue.top).max(0.0),
        )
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
        let Some(boite) = boite_du_groupe(b, &racines) else {
            return false;
        };
        let (dx, dy) = self.dans_la_marge(board_id, &m, boite);
        if dx == 0.0 && dy == 0.0 {
            return false;
        }
        self.move_selected(board_id, dx, dy);
        true
    }
}

#[cfg(test)]
mod tests;
