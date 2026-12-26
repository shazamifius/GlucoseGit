//! **Viser une flèche** (ARROW-1) : la plus proche du pointeur, à portée de la bande, le long
//! de la ligne brisée que le dessin trace.

use super::{distance_along, milieu_du_trace, morceaux_with, trace, Noeuds, BAND_PX};
use crate::geometry::Rect;
use crate::types::{Annotation, Board};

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
    // coupée à l'écran ; seule la bande est regardée (🐞 177, 🐞 179).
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

/// **Ce rectangle touche-t-il la flèche telle qu'elle se dessine ?** (🐞 367) Son trait, coudes et courbe compris, ou sa
/// pastille. La boîte qui l'entoure ne dit rien : une diagonale la remplit de vide, et un cadre tiré loin du trait la prenait.
pub fn touche(arrow: &Annotation, noeuds: impl Noeuds, cadre: Rect, regard: Regard) -> bool {
    let Some(morceaux) = morceaux_with(arrow, &noeuds as &dyn Noeuds) else {
        return false;
    };
    let pastille = milieu_du_trace(&morceaux).and_then(|m| noeuds.pastille(arrow, m));
    if pastille.is_some_and(|p| cadre.overlaps(p)) {
        return true;
    }
    let bords = [cadre.left, cadre.top, cadre.right(), cadre.bottom()];
    let tolerance = trace::quart_de_pixel(regard.echelle);
    let ecran = trace::ecran_du_monde(regard.pixels, regard.echelle);
    let ligne = trace::aplatir_dans(&morceaux, tolerance, bords, ecran);
    ligne.windows(2).any(|s| traverse(s[0], s[1], bords))
}

/// [`touche`], quand rien ne se dessine : les bouts sur les boîtes des nœuds, sans contourner personne.
pub fn touche_in(arrow: &Annotation, board: &Board, cadre: Rect) -> bool {
    let boites = super::boites_du_tableau(board);
    let regard = Regard {
        pixels: cadre.width.max(cadre.height) * board.viewport.scale,
        echelle: board.viewport.scale,
    };
    touche(arrow, |id: &str| boites.get(id).copied(), cadre, regard)
}

/// Ce segment passe-t-il dans ce rectangle, bords compris ? Il se rogne aux quatre bords (Liang et Barsky, 1984) : ce qu'il en
/// reste est ce qui est dedans.
fn traverse(a: (f64, f64), b: (f64, f64), [gauche, haut, droite, bas]: trace::Cadre) -> bool {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut entre, mut sort) = (0.0_f64, 1.0_f64);
    for (pas, reste) in [
        (-dx, a.0 - gauche),
        (dx, droite - a.0),
        (-dy, a.1 - haut),
        (dy, bas - a.1),
    ] {
        if pas == 0.0 {
            // Parallèle à ce bord : dehors d'un bout à l'autre, ou jamais.
            if reste < 0.0 {
                return false;
            }
        } else if pas < 0.0 {
            entre = entre.max(reste / pas);
        } else {
            sort = sort.min(reste / pas);
        }
    }
    entre <= sort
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
