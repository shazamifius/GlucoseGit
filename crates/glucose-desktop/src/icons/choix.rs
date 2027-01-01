//! **Ce qu'on fait de ce qui est choisi**, dans la barre du bas : l'origine d'un groupe, tourner et recadrer une photo.

use super::{grille, IconType};
use tiny_skia::{Paint, PathBuilder, PixmapMut, Stroke, Transform};

/// Ce qu'on fait d'une photo : la tourner, la recadrer (fiche 666).
pub(super) fn draw_photo_icon(
    pixmap: &mut PixmapMut,
    icon: IconType,
    paint: &Paint,
    stroke: &Stroke,
    ts: Transform,
) {
    let mut pb = PathBuilder::new();
    if icon == IconType::Tourner {
        // Trois quarts de cercle, de la droite vers le haut, et la pointe.
        pb.move_to(11.5, 7.5);
        pb.cubic_to(11.5, 9.98, 9.48, 12.0, 7.0, 12.0);
        pb.cubic_to(4.52, 12.0, 2.5, 9.98, 2.5, 7.5);
        pb.cubic_to(2.5, 5.02, 4.52, 3.0, 7.0, 3.0);
        pb.line_to(10.0, 3.0);
        pb.move_to(8.0, 1.0);
        pb.line_to(10.0, 3.0);
        pb.line_to(8.0, 5.0);
    } else {
        // Deux équerres qui se croisent.
        pb.move_to(4.0, 1.0);
        pb.line_to(4.0, 10.0);
        pb.line_to(13.0, 10.0);
        pb.move_to(1.0, 4.0);
        pb.line_to(10.0, 4.0);
        pb.line_to(10.0, 13.0);
    }
    if let Some(path) = pb.finish() {
        grille::tracer(pixmap, &path, paint, stroke, ts);
    }
}

/// **L'origine des transformations du groupe** (fiche 53 § 10) : les cadres au trait, les centres
/// pleins — ce qui tourne et grandit autour d'eux.
pub(super) fn draw_origine_icon(
    pixmap: &mut PixmapMut,
    icon: IconType,
    paint: &Paint,
    stroke: &Stroke,
    ts: Transform,
) {
    let cadres: &[(f32, f32, f32)] = if icon == IconType::OrigineCommune {
        &[(2.0, 2.0, 10.0)]
    } else {
        &[(1.0, 1.0, 6.0), (7.0, 7.0, 6.0)]
    };
    let mut traits = PathBuilder::new();
    let mut centres = PathBuilder::new();
    for &(x, y, cote) in cadres {
        if let Some(r) = tiny_skia::Rect::from_xywh(x, y, cote, cote) {
            traits.push_rect(r);
        }
        centres.push_circle(x + cote / 2.0, y + cote / 2.0, 1.2);
    }
    if let Some(path) = traits.finish() {
        grille::tracer(pixmap, &path, paint, stroke, ts);
    }
    if let Some(path) = centres.finish() {
        grille::remplir(pixmap, &path, paint, ts);
    }
}
