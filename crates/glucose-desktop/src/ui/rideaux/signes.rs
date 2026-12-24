//! **Les signes des languettes, tracés** : aucune police ne les porte tous, et tous ont le même trait.

use super::Boite;
use crate::icons::{draw_icon_scaled, IconType};
use crate::portee::Portee;
use crate::renderer::scale::fill_crisp;
use crate::theme::Theme;
use glucose_core::types::MembraneMode;
use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Rect, Transform};

/// **« + », tracé** (🐞 85) : à la police, il sortait mince et gris à côté des signes des modes ;
/// tracé, il a leur trait et leur blanc.
pub(super) fn croix(tampon: &mut PixmapMut, (x, y, w, h): Boite, theme: &Theme, s: f32) {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (bras, filet) = (12.0 * s, (1.5 * s).max(1.0));
    for (rx, ry, rw, rh) in [
        (cx - bras / 2.0, cy - filet / 2.0, bras, filet),
        (cx - filet / 2.0, cy - bras / 2.0, filet, bras),
    ] {
        if let Some(r) = Rect::from_xywh(rx, ry, rw, rh) {
            fill_crisp(tampon, r, theme.text_primary);
        }
    }
}

/// **Le signe d'un mode**, dessiné (aucune police ne le porte), d'un seul trait (🐞 85) :
/// « minimiser » est une petite boîte dans un cadre qui garde sa taille — le contenu rapetisse
/// dans le sien ; « étirer » est une boîte entre quatre coins tirés vers le dehors — elle grandit
/// pour contenir, le signe connu de « s'agrandir ».
pub(super) fn signe_du_mode(
    tampon: &mut PixmapMut,
    (x, y, w, h): Boite,
    (mode, allumee, theme): (MembraneMode, bool, &Theme),
    s: f32,
) {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let filet = (1.5 * s).max(1.0);
    let cadre = |tampon: &mut PixmapMut, (lw, lh): (f32, f32)| {
        for (rx, ry, rw, rh) in [
            (cx - lw / 2.0, cy - lh / 2.0, lw, filet),
            (cx - lw / 2.0, cy + lh / 2.0 - filet, lw, filet),
            (cx - lw / 2.0, cy - lh / 2.0, filet, lh),
            (cx + lw / 2.0 - filet, cy - lh / 2.0, filet, lh),
        ] {
            if let Some(r) = Rect::from_xywh(rx, ry, rw, rh) {
                fill_crisp(tampon, r, theme.text_primary);
            }
        }
    };
    // **L'état se dit à la forme** (ordre, 09/12) : le mode présent a son signe plein ;
    // l'autre n'est qu'un contour. La couleur du fond n'est qu'un renfort.
    let plein = |tampon: &mut PixmapMut, (lw, lh): (f32, f32)| {
        if let Some(r) = Rect::from_xywh(cx - lw / 2.0, cy - lh / 2.0, lw, lh) {
            fill_crisp(tampon, r, theme.text_primary);
        }
    };
    // Les quatre coins d'un carré de côté `c`, chacun deux bras de longueur `b`.
    let coins = |tampon: &mut PixmapMut, c: f32, b: f32| {
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (px, py) = (cx + sx * c / 2.0, cy + sy * c / 2.0);
            let gauche = if sx < 0.0 { px } else { px - b };
            let haut = if sy < 0.0 { py } else { py - b };
            let (fx, fy) = (
                if sx < 0.0 { px } else { px - filet },
                if sy < 0.0 { py } else { py - filet },
            );
            for (rx, ry, rw, rh) in [(gauche, fy, b, filet), (fx, haut, filet, b)] {
                if let Some(r) = Rect::from_xywh(rx, ry, rw, rh) {
                    fill_crisp(tampon, r, theme.text_primary);
                }
            }
        }
    };
    let dedans = if mode == MembraneMode::Minimized {
        cadre(tampon, (20.0 * s, 20.0 * s));
        (10.0 * s, 10.0 * s)
    } else {
        coins(tampon, 22.0 * s, 6.0 * s);
        (12.0 * s, 12.0 * s)
    };
    if allumee {
        plein(tampon, dedans);
    } else {
        cadre(tampon, dedans);
    }
}

/// **Le cadenas** d'un rideau tenu par un autre de ses appareils : rien ne s'ouvre d'ici.
pub(super) fn cadenas(tampon: &mut PixmapMut, (x, y, w, h): Boite, theme: &Theme, s: f32) {
    let cote = 16.0 * s;
    let coin = (x + (w - cote) / 2.0, y + (h - cote) / 2.0);
    let (icone, trait_) = (IconType::Lock, 1.2 * s);
    draw_icon_scaled(
        tampon,
        icone,
        coin.0,
        coin.1,
        cote,
        theme.text_primary,
        trait_,
    );
}

/// **Le globe de « Collaborer »** : en contour, le rideau n'est qu'à soi ; plein, d'autres le voient —
/// l'état se dit à la forme, comme celui des modes.
pub(super) fn globe(
    tampon: &mut PixmapMut,
    (x, y, w, h): Boite,
    (partage, theme): (bool, &Theme),
    s: f32,
) {
    let cote = 18.0 * s;
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let mut filet = theme.text_primary;
    if partage {
        let mut paint = Paint::default();
        paint.set_color(theme.text_primary);
        paint.anti_alias = true;
        if let Some(disque) = PathBuilder::from_circle(cx, cy, cote * 0.45) {
            tampon.remplir(&disque, &paint, FillRule::Winding, Transform::identity());
        }
        filet = theme.bg_header;
    }
    let coin = (cx - cote / 2.0, cy - cote / 2.0);
    draw_icon_scaled(
        tampon,
        IconType::Collab,
        coin.0,
        coin.1,
        cote,
        filet,
        1.2 * s,
    );
}
