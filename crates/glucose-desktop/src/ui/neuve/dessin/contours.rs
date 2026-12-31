//! **Un contour, dessiné dans sa case** (fiche 708) : un petit bloc, ses deux lignes, et ce qui l'entoure ; son mot dessous. La petite
//! case qui les ouvre montre celui du choix.

use super::super::rangee::{Case, Forme};
use super::super::Boite;
use super::{remplir, COIN_DE_CASE};
use crate::theme::Theme;
use crate::typography::{Face, TextStyle, Typography};
use crate::ui::couleurs::contours::dessiner_la_forme;
use glucose_core::store::Entourage;
use glucose_core::types::Contour;
use tiny_skia::PixmapMut;

/// Le bloc dessiné, dans une grande case et dans la petite, en points ; son haut, la base et le corps du mot.
const BLOC: (f32, f32) = (44.0, 27.0);
const PETIT: (f32, f32) = (21.0, 17.0);
const HAUT: f32 = 11.0;
const BASE: f32 = 56.0;
const CORPS: f32 = 11.5;

pub(super) fn dessiner(
    pixmap: &mut PixmapMut,
    (case, (x, y, w, h), survolee): (&Case, Boite, bool),
    (typo, theme, s): (&Typography, &Theme, f32),
) {
    let encre = match (case.active, survolee) {
        (true, _) => theme.text_accent,
        (_, true) => theme.text_primary,
        _ => theme.text_secondary,
    };
    let bloc = |(l, haut): (f32, f32), y: f32| (x + (w - l * s) / 2.0, y, l * s, haut * s);
    let voulu = match case.forme {
        Forme::Contour(voulu) => voulu,
        Forme::Contours(c) => {
            let place = bloc(PETIT, y + (h - PETIT.1 * s) / 2.0);
            return dessiner_la_forme(pixmap, place, c, (s, encre));
        }
        _ => return,
    };
    if case.active || survolee {
        let fond = if case.active {
            theme.bg_active
        } else {
            theme.bg_hover
        };
        let r = 4.0 * s;
        let dedans = (x + r, y + r, w - 2.0 * r, h - 2.0 * r);
        remplir(pixmap, dedans, COIN_DE_CASE * s, fond);
    }
    let place = bloc(BLOC, y + HAUT * s);
    match voulu {
        Entourage::Contour(c) => dessiner_la_forme(pixmap, place, c, (s, encre)),
        Entourage::Halo(_) | Entourage::Libre => {
            // La lueur, de plus en plus serrée, sous un bloc nu.
            let mut lueur = encre;
            lueur.set_alpha(0.14);
            for n in 0..4u8 {
                let d = 2.5 * f32::from(n) * s;
                let (bx, by, bl, bh) = place;
                let couche = (bx + d, by + d, bl - 2.0 * d, bh - 2.0 * d);
                remplir(pixmap, couche, bh / 2.0 - d, lueur);
            }
            dessiner_la_forme(pixmap, place, Contour::Nu, (s, encre));
        }
    }
    let corps = CORPS * s;
    let large = typo.measure_text(case.mot, corps, Face::Regular).0;
    let style = TextStyle {
        size: corps,
        color: encre,
        face: Face::Regular,
    };
    let (mx, my) = (x + (w - large) / 2.0, y + BASE * s - corps);
    typo.draw_text(pixmap, case.mot, mx, my, style);
}
