//! **Le fantôme** : la place où un nœud naîtrait, ou celle que l'aimant propose à la main.
//!
//! Le fantôme de l'aimant est toujours à quelques pixels de ce que la main tient. Le nœud redessiné
//! pâle ne s'y voit pas : dessous, ce qu'on tient le cache ; dessus, ses lignes se doublent et plus
//! rien ne se lit. Ce qui se voit, c'est **sa silhouette pleine et pâle, sous lui** : elle dépasse du
//! côté où elle le propose, et son trait fait le tour de la place entière.
//!
//! Elle se dessine par-dessus la scène, moins ce qu'on tient : les deux voies la peignent ainsi par
//! le même code, sans qu'aucune ait à la glisser entre deux nœuds.

use crate::params::Tenu;
use crate::portee::Portee;
use crate::renderer::arrondi::push_rounded_rect;
use crate::renderer::{card, estompe, folder, note};
use crate::theme::Theme;
use glucose_core::geometry::Rect;
use glucose_core::quadtree::Noeud;
use glucose_core::types::{Annotation, Viewport};
use tiny_skia::{BlendMode, FillRule, Paint, Path, PathBuilder, PixmapMut, Stroke, Transform};

/// **Le rayon des coins d'un nœud**, en unités du monde : celui de sa forme dessinée.
pub(crate) fn rayon(noeud: &Noeud) -> f32 {
    match noeud {
        Noeud::Annotation(a) if a.a_un_contour() => card::contour::rayon(a.tour().contour),
        Noeud::Annotation(Annotation::Membrane { .. }) => super::membranes::MEMBRANE_RADIUS,
        Noeud::Annotation(Annotation::Sticky { .. }) => note::STICKY_RADIUS,
        Noeud::Dossier(_) => folder::CORNER_RADIUS,
        _ => 0.0,
    }
}

/// Une boîte de l'écran : son coin, sa largeur, sa hauteur.
type Boite = (f32, f32, f32, f32);

/// Le fantôme à `place` : la boîte d'un nœud à naître, ou la silhouette de ce que la main `tenu`.
pub(in crate::renderer) fn dessiner(
    pixmap: &mut PixmapMut,
    theme: &Theme,
    (place, tenu): (Rect, Option<Tenu>),
    vp: &Viewport,
) {
    let Some(tenu) = tenu else {
        return super::dessiner_le_fantome(pixmap, theme, place, vp);
    };
    let rayon = tenu.rayon * vp.scale as f32;
    let (la, ici) = (a_l_ecran(place, vp), a_l_ecran(tenu.boite, vp));
    let (Some(forme), Some(tenue)) = (arrondie(la, rayon), arrondie(ici, rayon)) else {
        return;
    };
    let mut pale = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    pale.set_color(theme.rubberband_stroke);
    let gomme = Paint {
        blend_mode: BlendMode::DestinationOut,
        anti_alias: true,
        ..Paint::default()
    };
    for bande in bandes(la, au_coeur(ici, rayon)) {
        estompe::en_couche(pixmap, 1.0, bande, |couche, (x, y)| {
            let depuis = Transform::from_translate(-x, -y);
            couche.remplir(&forme, &pale, FillRule::Winding, depuis);
            couche.remplir(&tenue, &gomme, FillRule::Winding, depuis);
        });
    }
    let trait_ = Stroke {
        width: 1.0,
        ..Stroke::default()
    };
    pixmap.tracer(&forme, &pale, &trait_, Transform::identity());
}

fn a_l_ecran(r: Rect, vp: &Viewport) -> Boite {
    let (x, y) = vp.vers_l_ecran((r.left, r.top));
    let (l, h) = (r.width * vp.scale, r.height * vp.scale);
    (x as f32, y as f32, l as f32, h as f32)
}

fn arrondie((x, y, l, h): Boite, rayon: f32) -> Option<Path> {
    let mut chemin = PathBuilder::new();
    push_rounded_rect(&mut chemin, x, y, l, h, rayon);
    chemin.finish()
}

/// Le plus grand rectangle que des coins de ce rayon ne rognent pas, au pixel entier : ce que la main
/// tient y cache tout, donc rien ne s'y peint.
fn au_coeur((x, y, l, h): Boite, rayon: f32) -> Boite {
    let rayon = rayon.min(l / 2.0).min(h / 2.0);
    let coin = rayon * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
    let (x0, y0) = ((x + coin).ceil(), (y + coin).ceil());
    let (x1, y1) = ((x + l - coin).floor(), (y + h - coin).floor());
    (x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

/// Ce qui reste de `boite` hors de `coeur`, en quatre bandes de pixels entiers qui ne se recouvrent pas.
fn bandes((x, y, l, h): Boite, coeur: Boite) -> [Boite; 4] {
    let (x0, y0) = (x.floor(), y.floor());
    let (x1, y1) = ((x + l).ceil(), (y + h).ceil());
    let (cx0, cy0) = (coeur.0.clamp(x0, x1), coeur.1.clamp(y0, y1));
    let (cx1, cy1) = (
        (coeur.0 + coeur.2).clamp(cx0, x1),
        (coeur.1 + coeur.3).clamp(cy0, y1),
    );
    [
        (x0, y0, x1 - x0, cy0 - y0),
        (x0, cy1, x1 - x0, y1 - cy1),
        (x0, cy0, cx0 - x0, cy1 - cy0),
        (cx1, cy0, x1 - cx1, cy1 - cy0),
    ]
}

#[cfg(test)]
#[path = "fantome_tests.rs"]
mod tests;
