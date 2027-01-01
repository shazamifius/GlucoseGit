//! **Le fond de la minimap** : son cadre, puis ce qu'elle montre du contenu, chacun dans son tampon
//! (🐞 184) : un contenu qui change ne refait pas le cadre.

use super::{Cadrage, MinimapBounds};
use crate::portee::Portee;
use crate::renderer::sens::SensDesTextes;
use crate::theme::Theme;
use glucose_core::lentille::{Allumes, PALI};
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use tiny_skia::{Color, Paint, PathBuilder, Pixmap, PixmapMut, Rect, Stroke, Transform};

/// Peint un rectangle **opaque** en écrivant les pixels, sans construire de chemin.
///
/// # Pourquoi cette fonction existe
///
/// La minimap dessinait un `fill_rect` par nœud. Sur un document d'un million, cela fait un
/// million de chemins construits, alloués et rastérisés — pour une vignette de 180 × 120,
/// soit **trente-cinq rectangles par pixel**. Mesuré : 1 700 ms à chaque mutation du
/// document, le premier poste de l'application.
///
/// Un nœud y occupe deux à quatre pixels. Construire un chemin pour cela est hors de
/// proportion : le rectangle se réduit à quelques écritures directes.
///
/// # Ce que cela change à l'image, et pourquoi c'est admis
///
/// L'anti-crénelage disparaît sur ces rectangles : un pixel est peint si son **centre** tombe
/// dans le rectangle, sans demi-teinte sur les bords. C'est la règle que `tiny-skia` applique
/// lui-même quand on lui désactive le lissage, et sur des marques de deux pixels le résultat
/// est plus net plutôt que moins fidèle (R-46). Le cadre de la minimap et les dossiers, eux,
/// gardent leur tracé : ce sont des traits fins, où le lissage compte vraiment.
///
/// La couleur doit être opaque — c'est le cas de toutes celles qui passent ici — sans quoi il
/// faudrait composer au lieu d'écrire.
fn remplir_net(pixmap: &mut tiny_skia::PixmapMut, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let (largeur, hauteur) = (pixmap.width() as i32, pixmap.height() as i32);
    // Un pixel est peint quand son centre — en `i + 0,5` — tombe dans le rectangle.
    let borne = |de: f32, a: f32, max: i32| {
        let d = (de - 0.5).ceil().max(0.0) as i32;
        let f = (a - 0.5).ceil().clamp(0.0, max as f32) as i32;
        (d.min(max), f)
    };
    let (x0, x1) = borne(x, x + w, largeur);
    let (y0, y1) = borne(y, y + h, hauteur);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    let pixel = tiny_skia::PremultipliedColorU8::from_rgba(
        (color.red() * 255.0).round() as u8,
        (color.green() * 255.0).round() as u8,
        (color.blue() * 255.0).round() as u8,
        255,
    )
    .unwrap_or_else(|| tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 0, 255).expect("noir"));
    let pixels = pixmap.pixels_mut();
    for ligne in y0..y1 {
        let debut = (ligne * largeur + x0) as usize;
        let fin = (ligne * largeur + x1) as usize;
        pixels[debut..fin].fill(pixel);
    }
}

/// Le cadre de la minimap : son fond plein et sa bordure.
fn dessine_le_cadre(pixmap: &mut PixmapMut, theme: &Theme, mb: &MinimapBounds, s: f32) {
    // Le fond est un rectangle aligné sur les axes : l'anti-aliasing ne lui apporte rien et
    // lui coûte deux demi-teintes sur chaque bord (SCALE-3).
    if let Some(rect) = Rect::from_xywh(mb.mm_x, mb.mm_y, mb.mm_w, mb.mm_h) {
        crate::renderer::scale::fill_crisp(pixmap, rect, theme.minimap_bg);
    }
    let mut border_paint = Paint::default();
    border_paint.set_color(theme.minimap_border);
    let stroke = Stroke {
        width: 1.0 * s,
        ..Default::default()
    };
    let mut pb = PathBuilder::new();
    pb.move_to(mb.mm_x, mb.mm_y);
    pb.line_to(mb.mm_x + mb.mm_w, mb.mm_y);
    pb.line_to(mb.mm_x + mb.mm_w, mb.mm_y + mb.mm_h);
    pb.line_to(mb.mm_x, mb.mm_y + mb.mm_h);
    pb.close();
    if let Some(path) = pb.finish() {
        pixmap.tracer(&path, &border_paint, &stroke, Transform::identity());
    }
}

/// Où une boîte du monde tombe dans le tampon du contenu, cadré par `c`, et de quelle taille — jamais sous
/// `plancher`, sans quoi un nœud disparaîtrait de la carte.
pub(super) fn place_dans_la_carte(
    c: &Cadrage,
    boite: glucose_core::geometry::Rect,
    pad: f32,
    plancher: f32,
) -> (f32, f32, f32, f32) {
    (
        pad + ((boite.left - c.min_x) as f32 * c.scale),
        pad + ((boite.top - c.min_y) as f32 * c.scale),
        (boite.width as f32 * c.scale).max(plancher),
        (boite.height as f32 * c.scale).max(plancher),
    )
}

/// Mélange opaque de `fond` vers `encre` : `t` = 0 rend le fond, 1 l'encre.
fn melange(fond: Color, encre: Color, t: f32) -> Color {
    let m = |a: f32, b: f32| a + (b - a) * t;
    Color::from_rgba(
        m(fond.red(), encre.red()),
        m(fond.green(), encre.green()),
        m(fond.blue(), encre.blue()),
        1.0,
    )
    .unwrap_or(fond)
}

/// **Ce que la minimap montre du contenu** (🐞 67, fiche 297) : elle sert à se déplacer, donc à
/// reconnaître ses régions.
///
/// Diagnostic sur le tableau d'essai : les membranes se peignaient en un gris opaque (le même
/// que les photos), et les textes, un gris plus sombre (`text_muted`), par-dessus — ou
/// dessous, selon l'ordre du document. Sur un tableau étalé sur 14 000 unités, une grande
/// membrane devenait un aplat gris où les textes, de deux pixels, disparaissaient ; ses couleurs
/// n'étaient jamais lues.
///
/// Maintenant : les membranes d'abord, **les grandes avant les petites** (une imbriquée reste
/// visible), en teinte de leur couleur fondue dans le fond, avec un filet de leur couleur ;
/// puis les photos ; puis chaque texte et chaque note, en marque d'au moins trois pixels,
/// par-dessus tout. Une marque par nœud : jamais un nœud qui disparaît.
///
/// **Sa couleur, celle que le canevas lui donne** (🐞 114 : tous blancs) : un texte, celle de son
/// halo — la choisie, sinon sa famille, sinon le gris d'un texte seul ([`SensDesTextes::teinte`],
/// la même source) ; une note, son papier ([`crate::renderer::note::papier`]).
///
/// **Un mot allumé** (ALLUME-1) : les siens à l'encre du thème, par-dessus les autres, qui pâlissent.
fn dessine_le_contenu(
    pixmap: &mut PixmapMut,
    (board, focus): (&glucose_core::types::Board, Option<&str>),
    (theme, sens, allumes): (&Theme, &SensDesTextes, Option<&Allumes>),
    mb: &Cadrage,
    (pad, s): (f32, f32),
) {
    let fond = theme.minimap_bg;
    // **La place dessinée** (fiche 299, décision) : ce qu'une minimisée réduit se voit
    // dans sa boîte, pas à sa place vraie — la carte montre ce que l'œil voit, focus compris (🐞 229).
    let carte = glucose_core::membrane_reduite::carte_des_reductions(board, focus);
    let vue = |id: &str, r| crate::renderer::reduites::boite_dessinee(carte.as_ref(), id, r);
    let mut membranes: Vec<(&Annotation, glucose_core::geometry::Rect)> = board
        .annotations
        .iter()
        .filter(|a| matches!(a, Annotation::Membrane { .. }))
        .filter_map(|a| Some((a, vue(a.id(), a.rect()?))))
        .collect();
    membranes.sort_by(|a, b| {
        (b.1.width * b.1.height)
            .partial_cmp(&(a.1.width * a.1.height))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for (ann, boite) in membranes {
        let Annotation::Membrane { color, .. } = ann else {
            continue;
        };
        let (r, g, b) =
            crate::renderer::parse_hex_color(color.as_deref().unwrap_or(""), 136, 136, 136);
        let encre = Color::from_rgba8(r, g, b, 255);
        let (x, y, w, h) = place_dans_la_carte(mb, boite, pad, 4.0 * s);
        remplir_net(pixmap, x, y, w, h, melange(fond, encre, 0.30));
        let epaisseur = s.round().max(1.0);
        let filet = melange(fond, encre, 0.85);
        remplir_net(pixmap, x, y, w, epaisseur, filet);
        remplir_net(pixmap, x, y + h - epaisseur, w, epaisseur, filet);
        remplir_net(pixmap, x, y, epaisseur, h, filet);
        remplir_net(pixmap, x + w - epaisseur, y, epaisseur, h, filet);
    }
    let allume = |id: &str| allumes.is_some_and(|l| l.porte(id));
    let vu = |id: &str, couleur| match (allumes, allume(id)) {
        (None, _) => couleur,
        (_, true) => theme.text_primary,
        _ => melange(fond, couleur, PALI),
    };
    for img in &board.images {
        let (x, y, w, h) = place_dans_la_carte(mb, vue(&img.id, img.rect()), pad, 2.0 * s);
        remplir_net(pixmap, x, y, w, h, vu(&img.id, theme.minimap_element));
    }
    // Une flèche n'a pas de boîte et ne se dessine pas ici ; les textes et les notes ont la
    // leur, taille de naissance comprise, et un plancher de trois pixels pour rester visibles.
    let tous = || board.annotations_avec_rang().map(|(_, a)| a);
    let eteints = tous().filter(|a| !allume(a.id()));
    for ann in eteints.chain(tous().filter(|a| allume(a.id()))) {
        let (Annotation::Text { .. } | Annotation::Sticky { .. }) = ann else {
            continue;
        };
        let Some(boite) = ann.rect().map(|r| vue(ann.id(), r)) else {
            continue;
        };
        let couleur = match ann {
            Annotation::Sticky { bg_color, .. } => {
                crate::renderer::note::papier(bg_color.as_deref(), theme)
            }
            _ => {
                let (r, g, b) = sens.teinte(ann);
                Color::from_rgba8(r, g, b, 255)
            }
        };
        let (x, y, w, h) = place_dans_la_carte(mb, boite, pad, 3.0 * s);
        remplir_net(pixmap, x, y, w, h, vu(ann.id(), couleur));
    }
}

/// Les dossiers — fiche 06 § 9 : en pointillés, à LEUR couleur, et non en gris comme le reste
/// du contenu. C'est ce qui les distingue d'une membrane à l'œil, sur une carte de 180 px.
fn dessine_les_dossiers(
    pixmap: &mut PixmapMut,
    (board, focus): (&glucose_core::types::Board, Option<&str>),
    mb: &Cadrage,
    (pad, s): (f32, f32),
) {
    let folder_stroke = Stroke {
        width: 1.0 * s,
        dash: tiny_skia::StrokeDash::new(vec![2.0 * s, 2.0 * s], 0.0),
        ..Default::default()
    };
    let carte = glucose_core::membrane_reduite::carte_des_reductions(board, focus);
    for f in &board.folders {
        let boite = glucose_core::geometry::Rect::new(f.x, f.y, f.width, f.height);
        let boite = crate::renderer::reduites::boite_dessinee(carte.as_ref(), &f.id, boite);
        let (fx, fy, fw, fh) = place_dans_la_carte(mb, boite, pad, 4.0 * s);
        let (r, g, b) = crate::renderer::parse_hex_color(f.teinte(), 136, 136, 136);
        let mut folder_paint = Paint {
            anti_alias: true,
            ..Default::default()
        };
        folder_paint.set_color(Color::from_rgba8(r, g, b, 179));
        let mut fpb = PathBuilder::new();
        fpb.move_to(fx, fy);
        fpb.line_to(fx + fw, fy);
        fpb.line_to(fx + fw, fy + fh);
        fpb.line_to(fx, fy + fh);
        fpb.close();
        if let Some(path) = fpb.finish() {
            pixmap.tracer(&path, &folder_paint, &folder_stroke, Transform::identity());
        }
    }
}

/// **Dessine le fond de la minimap** — tout sauf le rectangle de la vue — en deux tampons de la
/// taille de la vignette, aux coordonnées de son coin : le cadre (son fond plein, sa bordure), qui se
/// pose tel quel ; le contenu, sur un fond transparent, au cadrage de `mb`.
pub(super) fn dessine_fond(
    store: &Store,
    (theme, sens): (&Theme, &SensDesTextes),
    mb: &MinimapBounds,
    s: f32,
) -> Option<(Pixmap, Pixmap)> {
    let board = store.active_board()?;
    let (w, h) = (mb.mm_w.ceil() as u32, mb.mm_h.ceil() as u32);
    let (mut cadre, mut contenu) = (Pixmap::new(w, h)?, Pixmap::new(w, h)?);
    let coin = MinimapBounds {
        mm_x: 0.0,
        mm_y: 0.0,
        ..mb.clone()
    };
    dessine_le_cadre(&mut cadre.as_mut(), theme, &coin, s);
    let pad = 6.0 * s;
    let toile = &mut contenu.as_mut();
    let vu = (board, store.focus.as_deref());
    let encres = (theme, sens, store.allumes());
    dessine_le_contenu(toile, vu, encres, &Cadrage::de(mb), (pad, s));
    dessine_les_dossiers(toile, vu, &Cadrage::de(mb), (pad, s));
    Some((cadre, contenu))
}
