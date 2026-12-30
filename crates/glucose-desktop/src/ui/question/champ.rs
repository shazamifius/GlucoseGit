//! **Le champ d'une question**, dessiné : le texte qu'on y écrit, sa sélection, son curseur.

use super::{remplir, Champ, Rangee, PAD, RAYON};
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use tiny_skia::{PixmapMut, Rect};

/// **Le champ** : un cadre plat, le texte qui glisse pour garder la tête de la sélection en
/// vue, la sélection surlignée, le curseur quand elle est vide.
pub(super) fn dessiner(
    pixmap: &mut PixmapMut,
    ((x, y, w, h), champ): (Rangee, &Champ),
    (typo, theme): (&Typography, &Theme),
    corps: f32,
    s: f32,
) {
    remplir(
        pixmap,
        (x, y, w, h),
        RAYON * s,
        theme.bg_canvas,
        Some(theme.border_medium),
    );
    let texte = champ.texte.as_str();
    let borne = |i: usize| {
        let mut i = i.min(texte.len());
        while !texte.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    let (ancre, tete) = (borne(champ.selection.anchor), borne(champ.selection.head));
    let mesure = |a: usize, b: usize| typo.measure_text(&texte[a..b], corps, Face::Regular).0;
    let marge = PAD * s / 2.0;
    let (debut, fin) = fenetre(texte, tete, (w - 2.0 * marge).max(1.0), mesure);
    let (gauche, haut) = (x + marge, y + (h - corps) / 2.0);
    let (bas, haut_sel) = (
        ancre.min(tete).clamp(debut, fin),
        ancre.max(tete).clamp(debut, fin),
    );
    let trait_ = |a: f32, b: f32| Rect::from_xywh(a, haut - corps * 0.15, b - a, corps * 1.3);
    if bas < haut_sel {
        let (a, b) = (
            gauche + mesure(debut, bas),
            gauche + mesure(debut, haut_sel),
        );
        if let Some(rect) = trait_(a, b) {
            crate::renderer::scale::fill_crisp(pixmap, rect, theme.text_selection);
        }
    }
    let style = TextStyle {
        size: corps,
        color: theme.text_primary,
        face: Face::Regular,
    };
    typo.draw_text(pixmap, &texte[debut..fin], gauche, haut, style);
    if ancre == tete {
        let a = gauche + mesure(debut, tete);
        if let Some(rect) = trait_(a, a + s.max(1.0)) {
            crate::renderer::scale::fill_crisp(pixmap, rect, theme.text_primary);
        }
    }
}

/// Ce que dit le bouton d'un champ vide.
const COLLER: &str = "Coller";

/// **« Coller », au bout de ce champ** : tout son haut, la cible d'un doigt.
pub(super) fn placer_coller(
    typo: &Typography,
    (x, y, w, h): Rangee,
    (corps, s): (f32, f32),
) -> Rangee {
    let large = typo.measure_text(COLLER, corps, Face::Regular).0 + 2.0 * PAD * s;
    let large = large.min(w);
    (x + w - large, y, large, h)
}

/// Un filet le sépare de ce qui s'écrit ; sous la main, il s'éclaire comme une réponse.
pub(super) fn dessiner_coller(
    pixmap: &mut PixmapMut,
    (x, y, w, h): Rangee,
    (typo, theme): (&Typography, &Theme),
    (corps, dessus): (f32, bool),
    s: f32,
) {
    if dessus {
        remplir(pixmap, (x, y, w, h), RAYON * s, theme.bg_hover, None);
    }
    if let Some(filet) = Rect::from_xywh(x.round(), y, 1.0, h) {
        crate::renderer::scale::fill_crisp(pixmap, filet, theme.border_medium);
    }
    let style = TextStyle {
        size: corps,
        color: theme.text_primary,
        face: Face::Regular,
    };
    typo.draw_text(pixmap, COLLER, x + PAD * s, y + (h - corps) / 2.0, style);
}

/// **La part du texte qui tient dans `place` et montre la tête** : on retire au début ce qui
/// pousse la tête hors du champ, puis à la fin ce qui dépasse. Des bornes de lettres.
pub fn fenetre(
    texte: &str,
    tete: usize,
    place: f32,
    mesure: impl Fn(usize, usize) -> f32,
) -> (usize, usize) {
    let suivant = |i: usize| glucose_core::text::selection::next_char(texte, i);
    let precedent = |i: usize| glucose_core::text::selection::prev_char(texte, i);
    let mut debut = 0;
    while debut < tete && mesure(debut, tete) > place {
        debut = suivant(debut);
    }
    let mut fin = texte.len();
    while fin > tete && mesure(debut, fin) > place {
        fin = precedent(fin);
    }
    (debut, fin)
}
