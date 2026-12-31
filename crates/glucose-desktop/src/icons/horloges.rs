//! **Les deux horloges** : le minuteur, et la Time Machine. Sorties de [`super`] (fiche 708), à sa limite de lignes.

use super::grille;
use tiny_skia::{Paint, PathBuilder, PixmapMut, Stroke, Transform};

/// Le minuteur : un cadran et son aiguille.
pub(super) fn draw_timer_icon(
    pixmap: &mut PixmapMut,
    paint: &Paint,
    stroke: &Stroke,
    ts: Transform,
) {
    // <circle cx="8" cy="9" r="6" strokeWidth="1.3"/>
    // <path d="M8 6v3.5l2 1.5"/> <path d="M6 2h4"/>
    let mut pb = PathBuilder::new();
    pb.push_circle(8.0, 9.0, 5.5);
    pb.move_to(8.0, 6.0);
    pb.line_to(8.0, 9.2);
    pb.line_to(10.0, 10.7);
    pb.move_to(6.0, 2.0);
    pb.line_to(10.0, 2.0);
    if let Some(path) = pb.finish() {
        grille::tracer(pixmap, &path, paint, stroke, ts);
    }
}

/// L'icône de la Time Machine, sur la grille de 16 : un cercle presque complet qui revient
/// vers la gauche, la pointe de la flèche, et les aiguilles — la forme « history » de Lucide.
pub(super) fn draw_history_icon(
    pixmap: &mut PixmapMut,
    paint: &Paint,
    stroke: &Stroke,
    ts: Transform,
) {
    let (cx, cy, r) = (8.0f32, 8.0f32, 6.0f32);
    let mut pb = PathBuilder::new();
    // De la gauche, en passant par le bas, la droite et le haut, jusqu'en haut à gauche.
    let (debut, fin) = (std::f32::consts::PI, -0.75 * std::f32::consts::PI);
    let pas = 32;
    for k in 0..=pas {
        let a = debut + (fin - debut) * k as f32 / pas as f32;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if k == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.move_to(2.0, 2.5);
    pb.line_to(2.0, 5.5);
    pb.line_to(5.0, 5.5);
    pb.move_to(8.0, 5.0);
    pb.line_to(8.0, 8.0);
    pb.line_to(10.5, 9.3);
    if let Some(path) = pb.finish() {
        grille::tracer(pixmap, &path, paint, stroke, ts);
    }
}
