//! **Un post-it plus petit que son texte** (536, fiche 706) : la fenêtre des cartes, sur un papier.
//!
//! Il grandit pendant qu'on écrit ([`hauteur_du_papier`]). Une main l'a fait plus petit que son texte : il
//! garde sa taille, montre des lignes entières, et dit combien restent cachées — le même défilement
//! ([`Fenetre`]), le même signe, la même molette que les cartes ([`crate::renderer::card::defile`]).

use super::{sticky_text_box, sticky_text_layout, STICKY_FONT, STICKY_PAD, STICKY_RADIUS};
use crate::renderer::card::defile::{Defilement, Fenetre};
use crate::renderer::card::CardLayout;
use crate::renderer::TextEditSession;
use crate::typography::Typography;
use glucose_core::types::Annotation;

/// **La hauteur qui montre tout `texte`** sur un papier de cette largeur, jamais sous `plancher`.
pub(crate) fn hauteur_du_papier(
    typographie: &Typography,
    texte: &str,
    largeur: f64,
    plancher: f64,
) -> f64 {
    let largeur = largeur as f32;
    let lignes = sticky_text_layout(typographie, texte, largeur).line_count();
    let ligne = sticky_text_box(largeur).line_height;
    f64::from(2.0 * STICKY_PAD + lignes.max(1) as f32 * ligne).max(plancher)
}

/// **Le papier et les lignes qu'il montre**, en unités monde : `lignes` lignes à partir de `premiere`,
/// dans sa taille. Trop bas pour une seule ligne, il les dit toutes cachées : rien ne déborde.
pub(super) fn papier_de(
    (largeur, hauteur): (f32, f32),
    (texte, lignes): (&str, usize),
    premiere: usize,
) -> CardLayout {
    let line_height = sticky_text_box(largeur).line_height;
    // Le millième de ligne des cartes (`dans_sa_place`) : la hauteur est passée par f32.
    let places = ((hauteur - 2.0 * STICKY_PAD) / line_height + 1e-3).floor();
    let fenetre = match places.max(0.0) as usize {
        0 => Fenetre {
            premiere: 0,
            visibles: 0,
            lignes: if texte.is_empty() { 0 } else { lignes },
        },
        places => Fenetre::dans(lignes, places, premiere),
    };
    CardLayout {
        height: hauteur,
        font: STICKY_FONT,
        line_height,
        pad_x: STICKY_PAD,
        pad_y: STICKY_PAD,
        radius: STICKY_RADIUS,
        fenetre,
        ..CardLayout::text_card(largeur, hauteur, lignes)
    }
}

/// **Le post-it `ann` tel qu'il se montre**, ou comme on l'écrit si `edition` le tient. `None` si ce
/// n'en est pas un : un opérateur n'a qu'un mot.
pub(in crate::renderer) fn papier_montre(
    (typographie, defilement): (&Typography, &Defilement),
    ann: &Annotation,
    edition: Option<&TextEditSession>,
) -> Option<CardLayout> {
    let Annotation::Sticky {
        text,
        operator: None,
        ..
    } = ann
    else {
        return None;
    };
    let (l, h) = ann.size()?;
    let texte = edition
        .filter(|e| e.ann_id == ann.id())
        .map_or(text.as_str(), |e| e.buffer.as_str());
    let lignes = sticky_text_layout(typographie, texte, l as f32).line_count();
    let premiere = defilement.premiere_ligne(ann.id());
    Some(papier_de((l as f32, h as f32), (texte, lignes), premiere))
}

impl crate::renderer::Renderer {
    /// **Une main a-t-elle fait ce post-it plus petit que son texte ?** Écrire ne l'agrandit plus.
    pub(crate) fn papier_serre(&self, ann: &Annotation) -> bool {
        papier_montre((&self.typography, &self.defilement), ann, None)
            .is_some_and(|p| p.fenetre.coupee())
    }
}

#[cfg(test)]
#[path = "serre_tests.rs"]
mod tests;
