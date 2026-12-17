//! **Viser une flèche** (ARROW-1) : la plus proche du pointeur, à portée de la bande, le long
//! de la ligne brisée que le dessin trace.

use super::{distance_along, milieu_du_trace, morceaux_with, trace, Noeuds, BAND_PX};
use crate::types::Annotation;

/// **Ce que le dessin regarde**, en pixels **physiques** : la plus grande dimension de son écran
/// et son échelle (celle de sa vue). Le clic les lit telles quelles : sa tolérance et ses coupes
/// sont celles du dessin, au même endroit ([`trace::quart_de_pixel`], [`trace::ecran_du_monde`]),
/// à toute densité (🐞 179). Les recalculer depuis l'échelle logique (`s / d × d`) ne retombe pas
/// toujours sur `s`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Regard {
    pub pixels: f64,
    pub echelle: f64,
}

/// La flèche la plus proche de `point`, si l'une d'elles est à portée de la bande.
///
/// À égalité, la **dernière** l'emporte : c'est celle qui est dessinée au-dessus, donc celle
/// que la main croit viser. Le même arbitrage que pour les nœuds empilés.
///
/// `scale` est l'échelle de la main (en pixels logiques) : elle mesure la bande. `regard` est
/// celui du dessin : il donne la tolérance et les coupes d'une courbe. Sans lui, la tolérance se
/// lit à l'échelle de la main, et une courbe se coupe à la taille de la bande.
pub fn at(
    annotations: &[Annotation],
    noeuds: impl Noeuds + Copy,
    point: (f64, f64),
    (scale, regard): (f64, Option<Regard>),
) -> Option<(&Annotation, f64)> {
    // La bande garde une épaisseur **écran** : une flèche ne devient pas plus dure à viser
    // parce qu'on s'est éloigné. C'est la même exception que les poignées (SCALE-1).
    let portee = BAND_PX / 2.0 / crate::types::Viewport::echelle_admise(scale);
    // On vise exactement ce qu'on voit : la même ligne brisée que le dessin, à sa tolérance,
    // coupée à son écran ; seule la bande est regardée (🐞 177, 🐞 179).
    let (tolerance, ecran) = match regard {
        Some(r) => (
            trace::quart_de_pixel(r.echelle),
            trace::ecran_du_monde(r.pixels, r.echelle),
        ),
        None => (trace::quart_de_pixel(scale), 2.0 * portee),
    };
    let mire = Mire {
        point,
        tolerance,
        cadre: [
            point.0 - portee,
            point.1 - portee,
            point.0 + portee,
            point.1 + portee,
        ],
        ecran,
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
