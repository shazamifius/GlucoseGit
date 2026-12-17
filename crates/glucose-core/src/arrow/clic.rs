//! **Viser une flèche** (ARROW-1) : la plus proche du pointeur, à portée de la bande, le long
//! de la ligne brisée que le dessin trace.

use super::{distance_along, milieu_du_trace, morceaux_with, trace, Noeuds, BAND_PX};
use crate::types::Annotation;

/// La flèche la plus proche de `point`, si l'une d'elles est à portée de la bande.
///
/// À égalité, la **dernière** l'emporte : c'est celle qui est dessinée au-dessus, donc celle
/// que la main croit viser. Le même arbitrage que pour les nœuds empilés.
///
/// `ecran` est la plus grande dimension de l'écran, dans les pixels de `scale` : le clic coupe
/// une courbe plus grande que lui aux mêmes endroits que le dessin (🐞 177). Sans lui, il la
/// coupe à la taille de sa bande.
pub fn at(
    annotations: &[Annotation],
    noeuds: impl Noeuds + Copy,
    point: (f64, f64),
    (scale, ecran): (f64, Option<f64>),
) -> Option<(&Annotation, f64)> {
    // La bande garde une épaisseur **écran** : une flèche ne devient pas plus dure à viser
    // parce qu'on s'est éloigné. C'est la même exception que les poignées (SCALE-1).
    let portee = BAND_PX / 2.0 / crate::types::Viewport::echelle_admise(scale);
    // On vise exactement ce qu'on voit : la même ligne brisée que le dessin, à la même
    // tolérance, coupée au même écran ; seule la bande est regardée (🐞 177).
    let mire = Mire {
        point,
        tolerance: trace::quart_de_pixel(scale),
        cadre: [
            point.0 - portee,
            point.1 - portee,
            point.0 + portee,
            point.1 + portee,
        ],
        ecran: ecran.map_or(2.0 * portee, |e| trace::ecran_du_monde(e, scale)),
    };
    annotations
        .iter()
        .filter_map(|a| viser(a, noeuds, mire).map(|d| (a, d)))
        .filter(|(_, d)| *d <= portee)
        .reduce(|meilleur, courant| {
            if courant.1 <= meilleur.1 {
                courant
            } else {
                meilleur
            }
        })
}

/// La distance du point à la flèche — nulle dans sa pastille, qui la vise autant que son trait
/// (fiche 146 : sur une flèche très courte, le clic sur l'étiquette choisissait la membrane).
fn viser(arrow: &Annotation, noeuds: impl Noeuds, mire: Mire) -> Option<f64> {
    let Mire {
        point,
        tolerance,
        cadre,
        ecran,
    } = mire;
    let morceaux = morceaux_with(arrow, &noeuds as &dyn Noeuds)?;
    let pastille = milieu_du_trace(&morceaux).and_then(|m| noeuds.pastille(arrow, m));
    if pastille.is_some_and(|p| p.contains_point(crate::geometry::Point::new(point.0, point.1))) {
        return Some(0.0);
    }
    distance_along(
        &trace::aplatir_dans(&morceaux, tolerance, cadre, ecran),
        point,
    )
}

/// **Ce qu'un clic vise** : son point, la précision du dessin, la bande autour du point (hors
/// d'elle, une courbe se remplace par sa corde, plus loin que la bande) et l'écran, qui décide
/// des coupes comme pour le dessin.
#[derive(Clone, Copy)]
struct Mire {
    point: (f64, f64),
    tolerance: f64,
    cadre: trace::Cadre,
    ecran: f64,
}
