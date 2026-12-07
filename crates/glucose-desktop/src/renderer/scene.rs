//! Les passes de scène qui ne sont pas des annotations : grille, membranes, images,
//! guides d'alignement et boîte de sélection élastique.
//!
//! Les membranes ont leur module ([`membranes`]) : leur forme, la loi des régions (fiche 105),
//! leurs titres, leurs poignées.
//!
//! Les guides, les poignées et les points de la grille gardent une **taille écran constante** :
//! c'est l'exception de SCALE-1. Les poignées elles-mêmes sont dessinées par
//! [`super::handles`], aux positions que le test de clic utilise (RESIZE-1).

pub mod grid;
pub(super) mod image;
pub(super) mod membranes;

use crate::canvas::world_to_screen;
use crate::theme::Theme;
use glucose_core::smart_align::SnapGuides;
use glucose_core::types::Viewport;
use tiny_skia::{Paint, PathBuilder, PixmapMut, Rect, Stroke, Transform};

/// **Les traits des guides de l'aimant** (SNAP-1) : un rectangle d'un pixel par guide, calé
/// sur la grille, d'un bord de la vue à l'autre — une liste, la même pour les deux voies
/// (🐞 50, fiche 280).
///
/// Ils se traçaient en trait d'un pixel posé à une fraction de pixel, dans la couche du
/// dessus. Sur la voie de la carte graphique, un guide vertical touchait alors **toutes** les
/// lignes de cette couche : effacées, relevées et envoyées sur le bus à chaque image du
/// glisser — 2,75 ms pour un trait qui ne bougeait pas. Comme le cadre de la minimap
/// (CHROME-1), ce qui traverse l'écran doit être un **nombre**, pas une image : la carte pose
/// ces rectangles après la couche du dessus, le processeur remplit les mêmes au même rang.
pub(super) fn traits_des_guides(
    theme: &Theme,
    guides: &SnapGuides,
    vp: &Viewport,
    (largeur, hauteur): (u32, u32),
    header_h: f32,
) -> Vec<super::zone::Rectangle> {
    let (largeur, hauteur) = (largeur as f32, hauteur as f32);
    // Le pixel qu'un trait d'un pixel centré ici couvrirait le plus.
    let pixel = |centre: f64| (centre as f32 - 0.5).round();
    let haut = header_h.round();
    let verticaux = guides.x.iter().flatten().filter_map(|&gx| {
        let x = pixel(world_to_screen(gx, 0.0, vp).0);
        Rect::from_ltrb(x, haut, x + 1.0, hauteur)
    });
    let horizontaux = guides.y.iter().flatten().filter_map(|&gy| {
        let sy = world_to_screen(0.0, gy, vp).1;
        if sy < f64::from(header_h) {
            return None;
        }
        let y = pixel(sy);
        Rect::from_ltrb(0.0, y, largeur, y + 1.0)
    });
    verticaux
        .chain(horizontaux)
        .map(|rect| super::zone::Rectangle {
            rect,
            couleur: theme.snap_guide,
        })
        .collect()
}

/// **L'élément à naître** sous un outil de création armé (PLACEMENT-1) : sa boîte, là où un
/// clic le poserait, à l'habit de la sélection élastique — une affordance monochrome, comme
/// toute la chrome, et qui ne ressemble à rien de ce qu'un document contient.
pub(super) fn dessiner_le_fantome(
    pixmap: &mut PixmapMut,
    theme: &Theme,
    fantome: glucose_core::geometry::Rect,
    vp: &Viewport,
) {
    let a = world_to_screen(fantome.left, fantome.top, vp);
    let b = world_to_screen(
        fantome.left + fantome.width,
        fantome.top + fantome.height,
        vp,
    );
    draw_selection_box(pixmap, theme, a, b);
}

/// Fiche 07 § 7.3 — la sélection élastique : contour blanc à 0,50 de 1 px, intérieur blanc
/// à 0,03. Monochrome, comme toute la chrome.
pub(super) fn draw_selection_box(
    pixmap: &mut PixmapMut,
    theme: &Theme,
    a: (f64, f64),
    b: (f64, f64),
) {
    let rect = Rect::from_xywh(
        a.0.min(b.0) as f32,
        a.1.min(b.1) as f32,
        (a.0 - b.0).abs() as f32,
        (a.1 - b.1).abs() as f32,
    );
    let Some(rect) = rect else {
        return;
    };
    let mut fill = Paint::default();
    fill.set_color(theme.rubberband_fill);
    pixmap.fill_rect(rect, &fill, Transform::identity(), None);

    let mut border = Paint::default();
    border.set_color(theme.rubberband_stroke);
    let stroke = Stroke {
        width: 1.0,
        ..Default::default()
    };
    pixmap.stroke_path(
        &PathBuilder::from_rect(rect),
        &border,
        &stroke,
        Transform::identity(),
        None,
    );
}
