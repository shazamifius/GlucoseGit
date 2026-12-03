//! La géométrie d'une flèche : le chemin qu'elle suit, et ce qui la désigne sous un curseur.
//!
//! # ARROW-1 — une flèche est une polyligne, et une seule fonction la décrit
//!
//! Elle part de `(x, y)`, passe par ses `waypoints` dans l'ordre, et finit en `(x2, y2)`.
//! Tout ce qui a besoin de la suivre — le test de clic, le dessin, le déplacement d'une
//! extrémité, l'étiquette posée au milieu — lit cette même suite de points. C'est la leçon
//! que la rotation a coûtée : deux endroits qui recalculent la même forme finissent par en
//! dessiner deux différentes.
//!
//! # Pourquoi une flèche n'était pas cliquable
//!
//! Glucose Tauri désigne la flèche sous le curseur par le **DOM** : une bande invisible de
//! 24 pixels d'épaisseur la double, et le navigateur dit laquelle a été touchée
//! (`ArrowSvgLayer.tsx`). L'arbitre de clic reçoit ce nom tout fait, par un champ nommé
//! `arrow_id`.
//!
//! Le portage a gardé le champ mais pas le navigateur : personne ne le remplissait, et
//! **aucune flèche n'était donc jamais sélectionnable**. Elle se voyait, elle ne se prenait
//! pas. Ici, c'est la géométrie qui répond, et le champ disparaît avec le trou.
//!
//! # ARROW-2 — une flèche s'accroche **au dessin**, pas après coup
//!
//! Glucose Tauri ne donne aucune poignée pour déplacer le bout d'une flèche : les deux
//! disques qu'il pose aux extrémités d'une flèche sélectionnée sont décoratifs, sans
//! aucun gestionnaire. Ce qui relie une flèche à un nœud, c'est **l'aimantation pendant
//! le tracé** (`snapToNearest`, `GlucoseCanvas.tsx`) : à l'appui pour l'origine, en continu
//! pendant le glisser pour la cible.
//!
//! C'est la différence entre une flèche qui **relie** et une flèche qui **flotte**, et
//! c'est ce qui manquait : DRAW-1 posait une flèche, mais elle ne s'accrochait à rien.
//! Depuis BOUT-1, ses deux bouts ont une poignée : glissés, ils s'accrochent par la même loi.
//!
//! # ARROW-3 — le coude se pose, se déplace et se retire au même endroit
//!
//! Une flèche sélectionnée montre deux sortes de poignées (`ArrowSvgLayer.tsx`) : un
//! disque sur chaque **coude** existant, qu'on glisse pour le déplacer et qu'un double-clic
//! retire, et un losange au **milieu de chaque tronçon**, dont l'appui insère un coude à
//! cet endroit. Poser, déplacer et retirer sont donc trois gestes sur un même objet.
//!
//! Les deux sortes vivent dans la même liste et se désignent par la même fonction, pour la
//! raison d'ARROW-1 : deux fonctions qui placent des poignées finiraient par les placer
//! ailleurs l'une que l'autre, et le clic manquerait ce que l'œil voit.

mod accroche;
pub mod aspect;
pub mod champ;
pub mod contour;
mod double;
mod enveloppe;
mod noeuds;
pub mod trace;

pub use accroche::{snap_parmi, snap_to_nearest, Snap, Visee, SNAP_DIST};
pub use double::{
    a_reprendre, qui_relie_deja, Paralleles, ECART_DES_PARALLELES, HAUTEUR_DE_PASTILLE,
};
pub use enveloppe::{boites_du_tableau, encre_vue, enveloppe_with};
pub use noeuds::{Bout, Itineraire, Noeuds};

use crate::arrow_anchor::{arrow_endpoints, de_l_interieur, ArrowAnchor};
use crate::geometry::{distance_to_segment, Rect};
use crate::quadtree::{noeud_au_rang, SpatialHash};
use crate::types::TextSelection;

use crate::types::Annotation;
use crate::types::Board;

/// Épaisseur de la bande qui désigne une flèche, en pixels **écran**.
///
/// C'est la valeur de Glucose Tauri (`strokeWidth={24}` sur un tracé transparent, en
/// `non-scaling-stroke`, donc constante à tout zoom). Un trait de deux pixels ne se vise pas :
/// c'est la bande qui se vise, et elle vaut la même chose qu'une poignée.
pub const BAND_PX: f64 = 24.0;

/// Les points par lesquels une flèche passe, dans l'ordre.
///
/// Rend `None` pour tout ce qui n'est pas une flèche, plutôt qu'une suite vide : « ce nœud
/// n'est pas une flèche » et « cette flèche n'a pas de point » ne sont pas la même chose.
pub fn path(arrow: &Annotation) -> Option<Vec<(f64, f64)>> {
    let Annotation::Arrow {
        x,
        y,
        x2,
        y2,
        waypoints,
        ..
    } = arrow
    else {
        return None;
    };
    let mut points = Vec::with_capacity(waypoints.len() + 2);
    points.push((*x, *y));
    points.extend(waypoints.iter().map(|p| (p.x, p.y)));
    points.push((*x2, *y2));
    Some(points)
}

/// L'ancre d'une extrémité : la boîte du nœud qu'elle désigne, ou le point brut.
///
/// Une flèche qui vise un nœud ne vise pas son centre : elle s'arrête sur son **bord**, du
/// côté d'où elle vient. C'est ce que [`crate::arrow_anchor`] sait faire depuis toujours —
/// cent soixante-dix-sept lignes écrites, testées, et que personne n'appelait.
///
/// Ancrée à un passage que le nœud sait mesurer, elle vise ce passage : même boîte, mais un
/// point de visée à sa hauteur — et, à côté du nœud, elle sort par le côté qui fait face, à
/// cette hauteur exacte (FLECHE-6).
fn anchor_of(
    noeuds: &impl Noeuds,
    (id, passage): (Option<&String>, Option<&TextSelection>),
    fallback: (f64, f64),
) -> ArrowAnchor {
    let Some((id, rect)) = id.and_then(|id| Some((id, noeuds.boite(id)?))) else {
        return ArrowAnchor::point(fallback.0, fallback.1);
    };
    let centre = rect.center();
    let ancres = crate::text_anchors::normalize_text_sel(passage);
    let hauteur = (!ancres.is_empty())
        .then(|| noeuds.hauteur_du_passage(id, &ancres))
        .flatten();
    let ancre = ArrowAnchor::with_box(
        centre.x,
        hauteur.map_or(centre.y, |h| rect.top + h),
        rect.left,
        rect.right(),
        rect.top,
        rect.bottom(),
    );
    match hauteur {
        Some(_) => ancre.au_passage(),
        None => ancre,
    }
}

/// **La boîte qu'une flèche contourne**, si ce nœud en est un : une carte, une note, une
/// photo (tournée comprise), un dossier. Une flèche n'en contourne pas une autre, et elle sort
/// d'une membrane pour relier deux domaines. Le dessin et le contrôleur du tableau (fiche 184)
/// lisent la même règle.
pub fn obstacle(noeud: crate::quadtree::Noeud<'_>) -> Option<Rect> {
    use crate::quadtree::Noeud;
    match noeud {
        Noeud::Image(i) => Some(i.bounds()),
        Noeud::Annotation(a @ (Annotation::Text { .. } | Annotation::Sticky { .. })) => a.rect(),
        Noeud::Annotation(_) => None,
        Noeud::Dossier(f) => Some(f.rect()),
    }
}

/// **Ce qui barre le chemin d'une flèche** (fiche 229, bulle 26 : une longue flèche droite
/// traversait toute une membrane en diagonale, « juste parce que les deux sont loin ») : un bloc
/// ([`obstacle`]), et une membrane — qu'une flèche longe plutôt que de la couper. Celle d'où elle
/// part ou où elle arrive contient l'un de ses bouts : elle ne se contourne pas (`contour.rs`),
/// et la flèche en sort ou y entre tout droit.
pub fn barre_le_chemin(noeud: crate::quadtree::Noeud<'_>) -> Option<Rect> {
    use crate::quadtree::Noeud;
    match noeud {
        Noeud::Annotation(a @ Annotation::Membrane { .. }) => a.rect(),
        n => obstacle(n),
    }
}

/// La boîte d'un nœud du tableau, quelle que soit sa nature.
pub fn node_rect(board: &Board, id: &str) -> Option<Rect> {
    crate::quadtree::noeud_par_id(board, id)?.rect()
}

/// **Un lien touche-t-il ce nœud ?** — c'est une flèche, ou le bout de l'une : ce que le menu
/// demande avant d'offrir « Montrer ses liens » (LIEN-3, fiche 102). Le survol la posait aussi
/// avant de redessiner (LIEN-1) ; depuis LIEN-4, il demande si la main change un lien à l'écran
/// (`la_main_change_un_lien`, fiche 103), et le sabotage de cette ligne ne tombait plus que par le
/// menu (fiche 104).
pub fn touche_un_lien(board: &Board, noeud: &str) -> bool {
    board.annotations.iter().any(|a| match a {
        Annotation::Arrow {
            id,
            source_id,
            target_id,
            ..
        } => {
            id == noeud
                || source_id.as_deref() == Some(noeud)
                || target_id.as_deref() == Some(noeud)
        }
        _ => false,
    })
}

/// **L'emprise d'un nœud** : son encre ([`Annotation::encre`] — le titre d'une membrane ; pour
/// une flèche, l'enveloppe de son tracé ancré, ANCRE-1), ou la boîte d'une photo ou d'un dossier
/// — la boîte que `F` cadre (`Store::selection_bounds`), et celle vers laquelle on vole.
/// [`node_rect`] reste la boîte où une flèche s'accroche : une flèche n'en a pas.
pub fn emprise(board: &Board, id: &str) -> Option<Rect> {
    board
        .annotations
        .iter()
        .find(|a| a.id() == id)
        .map(|a| encre_vue(a, |n: &str| node_rect(board, n)))
        .or_else(|| node_rect(board, id))
}

/// **La boîte d'un nœud, retrouvée par l'index spatial** — en temps constant, là où
/// [`node_rect`] parcourt le tableau.
///
/// L'identifiant trouvé au rang est vérifié : un index qui aurait une passe de retard ne fait
/// pas viser le mauvais nœud, il fait seulement chercher par le tableau.
pub fn node_rect_indexe(board: &Board, index: &SpatialHash, id: &str) -> Option<Rect> {
    if let Some(noeud) = index.rang_de(id).and_then(|r| noeud_au_rang(board, r)) {
        if noeud.id() == id {
            return noeud.rect();
        }
    }
    node_rect(board, id)
}

/// Les points par lesquels une flèche passe **une fois ancrée** à ce qu'elle relie.
///
/// C'est la même suite que [`path`], sauf que les deux bouts sont ramenés sur le périmètre
/// des nœuds visés. Le brancher **ici** le propage partout d'un coup : le test de clic, la
/// sélection élastique et le dessin lisent tous cette fonction, donc aucun d'eux ne peut
/// voir une flèche ailleurs que là où elle est (ARROW-1).
pub fn path_with(arrow: &Annotation, noeuds: impl Noeuds) -> Option<Vec<(f64, f64)>> {
    trace_with(arrow, noeuds).map(|(points, _)| points)
}

/// Les points du tracé, et s'il se courbe : une flèche courbe, ou une flèche droite écartée de
/// ses parallèles (fiche 149 § 2), qui s'arrondit par son point écarté.
fn trace_with(arrow: &Annotation, noeuds: impl Noeuds) -> Option<(Vec<(f64, f64)>, bool)> {
    let Annotation::Arrow {
        x,
        y,
        x2,
        y2,
        waypoints,
        source_id,
        target_id,
        source_text_sel,
        target_text_sel,
        ..
    } = arrow
    else {
        return None;
    };
    // Une flèche libre, sans nœud à ses bouts, contourne comme les autres : sans boîte, son
    // ancrage laisse ses points tels quels.
    let depart = anchor_of(
        &noeuds,
        (source_id.as_ref(), source_text_sel.as_ref()),
        (*x, *y),
    );
    let arrivee = anchor_of(
        &noeuds,
        (target_id.as_ref(), target_text_sel.as_ref()),
        (*x2, *y2),
    );
    // Pliée par la main, elle garde sa visée.
    let (depart, arrivee) = match waypoints.is_empty() {
        true => de_l_interieur(depart, arrivee),
        false => (depart, arrivee),
    };
    // Une flèche contourne ce qu'elle traverserait (FLECHE-5) ; une flèche que la main a pliée
    // passe par ses coudes, et contourne entre eux (COUDE-2, fiche 191).
    let coudes: Vec<(f64, f64)> = waypoints.iter().map(|p| (p.x, p.y)).collect();
    let mut etapes = contourner(arrow, &noeuds, (depart, arrivee), &coudes);
    // Droite et parmi des parallèles : elle passe à côté des autres, par un point écarté.
    let ecartee = etapes
        .is_empty()
        .then(|| noeuds.paralleles(arrow))
        .flatten()
        .and_then(|rang| {
            double::ecartee(arrow, rang, ((depart.x, depart.y), (arrivee.x, arrivee.y)))
        });
    etapes.extend(ecartee);
    let (debut, fin) = extremites(depart, arrivee, &etapes);
    let mut points = Vec::with_capacity(etapes.len() + 2);
    points.push(debut);
    points.extend(etapes);
    points.push(fin);
    Some((points, est_courbe(arrow) || ecartee.is_some()))
}

/// Les deux extrémités d'une flèche qui passe par ces étapes : chacune sort de son bloc du côté
/// de l'étape qui la suit.
fn extremites(
    depart: ArrowAnchor,
    arrivee: ArrowAnchor,
    etapes: &[(f64, f64)],
) -> ((f64, f64), (f64, f64)) {
    // `Point2D` est le point du **document**, `Point` celui de la géométrie : deux types
    // pour une même notion, dont la fusion dépasse ce chantier. La conversion est ici, à
    // l'unique frontière où les deux se rencontrent.
    let etapes: Vec<crate::geometry::Point> = etapes
        .iter()
        .map(|p| crate::geometry::Point::new(p.0, p.1))
        .collect();
    let bouts = arrow_endpoints(depart, arrivee, &etapes);
    ((bouts.start.x, bouts.start.y), (bouts.end.x, bouts.end.y))
}

/// **L'itinéraire d'une flèche** (FLECHE-5), de l'ancre de sa source à celle de sa cible par
/// ses coudes — retenu par `noeuds` s'il sait retenir. Courbe, elle se resserre là où elle
/// mordrait.
///
/// **Un coude est un point de passage, pas une ligne droite** (COUDE-2, fiche 191) : le
/// 27/11, une flèche qu'il avait pliée zigzaguait au milieu des textes de sa bulle, parce
/// qu'une flèche pliée ne contournait rien. Chaque tronçon d'un coude au suivant contourne
/// donc comme une flèche entière ; les coudes restent où la main les a mis. Un coude posé
/// **dans** un nœud le traverse : on ne sort pas d'une boîte où l'on est (`contour`) — la main
/// qui l'y met l'a voulu.
fn contourner(
    arrow: &Annotation,
    noeuds: &impl Noeuds,
    (depart, arrivee): (ArrowAnchor, ArrowAnchor),
    coudes: &[(f64, f64)],
) -> Vec<(f64, f64)> {
    let bout = |a: ArrowAnchor| Bout {
        point: (a.x, a.y),
        boite: a
            .box_rect
            .map(|b| Rect::new(b.left, b.top, b.right - b.left, b.bottom - b.top)),
    };
    let cle = Itineraire {
        fleche: arrow.id(),
        depart: bout(depart),
        arrivee: bout(arrivee),
        courbe: est_courbe(arrow),
        coudes,
    };
    // **Ce que contient un bout n'est pas un obstacle** (FLECHE-7) : la flèche s'arrête au bord
    // de sa source et de sa cible, rien de leur intérieur ne se voit. Vers une membrane, elle
    // contournait les nœuds qu'elle porte jusqu'à son centre, puis revenait à son bord (sa
    // capture du 23/11, fiche 134). La règle ne change pas d'un tronçon à l'autre : le problème
    // reste le plus court chemin entre des boîtes (`contour`).
    let interieurs = [cle.depart.boite, cle.arrivee.boite];
    noeuds.itineraire(&cle, &mut || {
        let mut requete = |zone: Rect, sortie: &mut Vec<Rect>| {
            noeuds.obstacles(zone, sortie);
            sortie.retain(|o| !interieurs.iter().flatten().any(|b| b.contains_rect(*o)));
        };
        let passages = std::iter::once(cle.depart.point)
            .chain(coudes.iter().copied())
            .chain(std::iter::once(cle.arrivee.point))
            .collect::<Vec<_>>();
        let mut etapes = Vec::new();
        for (k, troncon) in passages.windows(2).enumerate() {
            if k > 0 {
                etapes.push(troncon[0]);
            }
            etapes.extend(contour::itineraire(troncon[0], troncon[1], &mut requete));
        }
        if cle.courbe && !etapes.is_empty() {
            let bouts = |e: &[(f64, f64)]| extremites(depart, arrivee, e);
            // Ses coudes aussi : un bloc où la main en a posé un ne se contourne pas.
            contour::resserrer(&mut etapes, &bouts, &passages, &mut requete);
        }
        etapes
    })
}

/// La distance d'un point du monde à une flèche, ou `None` si ce n'en est pas une.
///
/// C'est la plus courte distance à l'un de ses segments : une polyligne n'est pas plus loin
/// que son tronçon le plus proche.
pub fn distance_to(arrow: &Annotation, point: (f64, f64)) -> Option<f64> {
    distance_along(&path(arrow)?, point)
}

/// La même distance, à une flèche **ancrée** et telle qu'elle se dessine — courbe comprise :
/// c'est là où on la voit qu'on la vise (FLECHE-1).
///
/// `tolerance` est la précision, en unités du monde, avec laquelle une courbe se remplace
/// par une ligne brisée pour la mesurer ; un segment se mesure exactement.
pub fn distance_to_with(
    arrow: &Annotation,
    noeuds: impl Noeuds,
    point: (f64, f64),
    tolerance: f64,
) -> Option<f64> {
    let brisee = trace::aplatir(&morceaux_with(arrow, noeuds)?, tolerance);
    distance_along(&brisee, point)
}

/// Une flèche est-elle courbe ? Le champ de Tauri, `arrowType: "curved"`.
pub fn est_courbe(arrow: &Annotation) -> bool {
    matches!(arrow, Annotation::Arrow { arrow_type: Some(t), .. } if t == "curved")
}

/// **Les morceaux qu'une flèche ancrée dessine** — la description que le dessin, le clic,
/// les poignées et l'étiquette lisent tous (FLECHE-1, loi L4).
pub fn morceaux_with(arrow: &Annotation, noeuds: impl Noeuds) -> Option<Vec<trace::Morceau>> {
    let (points, courbe) = trace_with(arrow, noeuds)?;
    Some(trace::morceaux(&points, courbe))
}

/// Les mêmes morceaux, pour une flèche de ce tableau.
pub fn morceaux_in(arrow: &Annotation, board: &Board) -> Option<Vec<trace::Morceau>> {
    morceaux_with(arrow, |id: &str| node_rect(board, id))
}

/// La plus courte distance d'un point à une polyligne.
fn distance_along(points: &[(f64, f64)], point: (f64, f64)) -> Option<f64> {
    points
        .windows(2)
        .map(|seg| distance_to_segment(point, seg[0], seg[1]))
        .fold(None, |acc: Option<f64>, d| {
            Some(acc.map_or(d, |m| m.min(d)))
        })
}

/// La flèche la plus proche de `point`, si l'une d'elles est à portée de la bande.
///
/// À égalité, la **dernière** l'emporte : c'est celle qui est dessinée au-dessus, donc celle
/// que la main croit viser. Le même arbitrage que pour les nœuds empilés.
pub fn at(
    annotations: &[Annotation],
    noeuds: impl Noeuds + Copy,
    point: (f64, f64),
    scale: f64,
) -> Option<(&Annotation, f64)> {
    // La bande garde une épaisseur **écran** : une flèche ne devient pas plus dure à viser
    // parce qu'on s'est éloigné. C'est la même exception que les poignées (SCALE-1).
    let portee = BAND_PX / 2.0 / scale.max(1e-6);
    // Un quart de pixel : la ligne brisée qui remplace une courbe ne se distingue pas d'elle
    // à l'écran, donc on vise exactement ce qu'on voit.
    let tolerance = 0.25 / scale.max(1e-6);
    annotations
        .iter()
        .filter_map(|a| viser(a, noeuds, point, tolerance).map(|d| (a, d)))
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
fn viser(
    arrow: &Annotation,
    noeuds: impl Noeuds,
    point: (f64, f64),
    tolerance: f64,
) -> Option<f64> {
    let morceaux = morceaux_with(arrow, &noeuds as &dyn Noeuds)?;
    let pastille = milieu_du_trace(&morceaux).and_then(|m| noeuds.pastille(arrow, m));
    if pastille.is_some_and(|p| p.contains_point(crate::geometry::Point::new(point.0, point.1))) {
        return Some(0.0);
    }
    distance_along(&trace::aplatir(&morceaux, tolerance), point)
}

/// Rayon d'une poignée de flèche, en pixels **écran** (Glucose Tauri : `6 / vpScale`).
pub const HANDLE_RADIUS_PX: f64 = 6.0;

/// Rayon de **saisie** d'une poignée, en pixels écran (Glucose Tauri : `16 / vpScale`).
///
/// Plus large que ce qu'on voit, comme toute affordance : on vise un disque de six pixels,
/// on l'attrape à seize. C'est la même exception à SCALE-1 que la bande d'ARROW-1.
pub const HANDLE_GRAB_PX: f64 = 16.0;

/// L'un des deux bouts d'une flèche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extremite {
    /// Celui d'où elle part : sa source.
    Depart,
    /// Celui où elle arrive : sa cible.
    Arrivee,
}

/// Ce qu'une poignée de flèche désigne.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleKind {
    /// Le coude d'index donné : on le glisse pour le déplacer, un double-clic le retire.
    Bend(usize),
    /// Le milieu du tronçon d'index donné : un appui y **insère** un coude.
    Midpoint(usize),
    /// **BOUT-1 — un bout** : on le glisse sur un autre nœud, qu'il rejoint, ou dans le vide, où
    /// il reste libre. Glucose Tauri n'en donnait aucune ; sa capture du 17/11 : *« aucun système
    /// permettant de bouger indépendamment les points A et B d'une flèche »*.
    Extremite(Extremite),
}

/// Une poignée de flèche : ce qu'elle désigne, et où elle se trouve dans le monde.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrowHandle {
    pub kind: HandleKind,
    pub at: (f64, f64),
}

/// Les poignées d'une flèche, dans l'ordre où elles se dessinent.
///
/// Les milieux d'abord, les coudes ensuite : un coude se dessine **par-dessus** le milieu
/// du tronçon qu'il vient de couper, et c'est aussi l'ordre dans lequel on veut les
/// attraper — voir [`handle_at`].
pub fn handles(arrow: &Annotation, noeuds: impl Noeuds) -> Vec<ArrowHandle> {
    let Some(points) = path_with(arrow, noeuds) else {
        return Vec::new();
    };
    // Le milieu d'un tronçon est pris **sur le tracé** : sur une flèche courbe, le milieu de
    // la corde tomberait à côté du trait, et la poignée flotterait dans le vide.
    let troncons = trace::morceaux(&points, est_courbe(arrow));
    let milieux = troncons.iter().enumerate().map(|(index, m)| ArrowHandle {
        kind: HandleKind::Midpoint(index),
        at: m.milieu(),
    });
    // Les coudes sont les points **intérieurs** du chemin ; les deux bouts ont leur poignée
    // à eux (BOUT-1), là où le trait touche son nœud.
    let coudes = points
        .iter()
        .enumerate()
        .skip(1)
        .take(points.len().saturating_sub(2))
        .map(|(index, at)| ArrowHandle {
            kind: HandleKind::Bend(index - 1),
            at: *at,
        });
    let bouts = [
        (Extremite::Depart, points.first()),
        (Extremite::Arrivee, points.last()),
    ]
    .into_iter()
    .filter_map(|(bout, at)| {
        Some(ArrowHandle {
            kind: HandleKind::Extremite(bout),
            at: *at?,
        })
    });
    milieux.chain(coudes).chain(bouts).collect()
}

/// La poignée sous ce point, si l'une d'elles est à portée de saisie (ARROW-3).
///
/// Un **coude** l'emporte sur un milieu à égalité de distance, et il l'emporte même de
/// justesse : c'est celui qui se dessine au-dessus, et surtout c'est le geste qu'on refait
/// le plus. Sans cette préférence, redéplacer un coude qu'on vient de poser au milieu d'un
/// tronçon insérerait un second coude par-dessus le premier.
pub fn handle_at(
    arrow: &Annotation,
    noeuds: impl Noeuds,
    point: (f64, f64),
    scale: f64,
) -> Option<ArrowHandle> {
    let portee = HANDLE_GRAB_PX / scale.max(1e-6);
    handles(arrow, noeuds)
        .into_iter()
        .map(|h| {
            let distance = (h.at.0 - point.0).hypot(h.at.1 - point.1);
            (h, distance)
        })
        .filter(|(_, d)| *d <= portee)
        // Un rang explicite plutôt qu'une condition composée : « le coude gagne, puis le
        // plus proche » se lit, alors qu'un `si préféré ou plus proche` laissait un milieu
        // très proche battre un coude — ce qui aurait inséré un coude par-dessus un coude.
        .min_by(|(a, da), (b, db)| {
            // Un coude, puis un bout, puis un milieu : sur une flèche courte, le milieu tombe
            // près des bouts, et c'est le bout qu'on vient chercher (BOUT-1).
            let rang = |h: &ArrowHandle| match h.kind {
                HandleKind::Bend(_) => 0,
                HandleKind::Extremite(_) => 1,
                HandleKind::Midpoint(_) => 2,
            };
            rang(a).cmp(&rang(b)).then(da.total_cmp(db))
        })
        .map(|(h, _)| h)
}

/// Le point du chemin où une flèche porte ce qu'elle dit — étiquette et prédicat.
///
/// Le **milieu du tronçon médian**, et non le milieu de la corde : sur une flèche coudée,
/// le milieu de la corde tombe souvent à côté du trait, parfois très loin, et l'étiquette
/// s'y détacherait de ce qu'elle nomme. Glucose Tauri place le sien exactement là
/// (`ArrowSvgLayer.tsx`, `midSeg = Math.floor(n / 2)`).
///
/// Sur une flèche courbe, c'est le milieu du morceau médian **sur la courbe** (FLECHE-1).
pub fn label_anchor(arrow: &Annotation, noeuds: impl Noeuds) -> Option<(f64, f64)> {
    milieu_du_trace(&morceaux_with(arrow, noeuds)?)
}

/// Le point où une flèche porte ce qu'elle dit, lu sur ses morceaux déjà calculés.
pub fn milieu_du_trace(morceaux: &[trace::Morceau]) -> Option<(f64, f64)> {
    // `n` points font `n − 1` morceaux ; le tronçon médian de Tauri, entre les points
    // `⌊n/2⌋ − 1` et `⌊n/2⌋`, est le morceau `⌊n/2⌋ − 1`.
    let n = morceaux.len() + 1;
    Some(morceaux.get((n / 2).saturating_sub(1))?.milieu())
}

/// Le même point, pour une flèche de ce tableau.
pub fn label_anchor_in(arrow: &Annotation, board: &Board) -> Option<(f64, f64)> {
    label_anchor(arrow, |id: &str| node_rect(board, id))
}

/// Le chemin d'une flèche ancrée dans son tableau — le raccourci courant de [`path_with`].
pub fn path_in(arrow: &Annotation, board: &Board) -> Option<Vec<(f64, f64)>> {
    path_with(arrow, |id: &str| node_rect(board, id))
}

#[cfg(test)]
mod tests;
