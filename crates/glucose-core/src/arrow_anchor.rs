//! Ancrage des flèches au périmètre des blocs — 0 dépendance.
//!
//! # FLECHE-6 — une flèche ancrée à un passage le pointe (fiche 76)
//!
//! Le bout d'une flèche vise un point de son nœud — le milieu, ou, ancrée à un passage
//! (FLECHE-4), le milieu **à la hauteur du passage** — et s'arrête au bord, sur la droite qui y
//! mène. C'est la loi de Glucose Tauri. Elle trahit l'ancre dès que la flèche arrive en biais :
//! venue de loin au-dessus d'une page longue, elle touche le bord du haut, et la citation
//! qu'elle désigne est quatre cents unités plus bas. Elle ne pointe plus rien.
//!
//! Une ancre de passage sort donc **par le côté qui fait face** à ce qu'elle relie, **à la
//! hauteur exacte du passage**, chaque fois que ce qu'elle relie est à côté du nœud (hors de sa
//! largeur) : la droite qui part d'un point du côté gauche vers un point plus à gauche ne
//! traverse jamais le nœud. Juste au-dessus ou au-dessous, il n'y a pas de côté qui fasse face :
//! la loi d'avant reste. Aucun seuil : la frontière est le bord du nœud lui-même.

use crate::geometry::Point;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorBox {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrowAnchor {
    pub x: f64,
    pub y: f64,
    pub box_rect: Option<AnchorBox>,
    /// `y` est la hauteur d'un passage que la flèche désigne (FLECHE-6).
    pub passage: bool,
}

impl ArrowAnchor {
    pub fn point(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            box_rect: None,
            passage: false,
        }
    }

    pub fn with_box(x: f64, y: f64, left: f64, right: f64, top: f64, bottom: f64) -> Self {
        Self {
            x,
            y,
            box_rect: Some(AnchorBox {
                left,
                right,
                top,
                bottom,
            }),
            passage: false,
        }
    }

    /// La même ancre, dont la hauteur est celle d'un passage (FLECHE-6).
    pub fn au_passage(self) -> Self {
        Self {
            passage: true,
            ..self
        }
    }
}

pub const ANCHOR_MARGIN: f64 = 12.0;
pub const MIN_ARROW_LEN: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
struct PerimeterExit {
    x: f64,
    y: f64,
    ux: f64,
    uy: f64,
}

fn perimeter_exit(anchor: ArrowAnchor, target: Point) -> PerimeterExit {
    let ax = anchor.x;
    let ay = anchor.y;
    let dx = target.x - ax;
    let dy = target.y - ay;
    let len = f64::hypot(dx, dy);

    let b = match anchor.box_rect {
        Some(b) if len > 0.0 => b,
        _ => {
            return PerimeterExit {
                x: ax,
                y: ay,
                ux: 0.0,
                uy: 0.0,
            }
        }
    };

    // FLECHE-6 : à côté du nœud, le côté qui fait face, à la hauteur du passage.
    let cote = (target.x > b.right)
        .then_some(b.right)
        .or((target.x < b.left).then_some(b.left));
    if let Some(x) = cote.filter(|_| anchor.passage) {
        let (dx, dy) = (target.x - x, target.y - ay);
        let len = f64::hypot(dx, dy);
        return PerimeterExit {
            x,
            y: ay,
            ux: dx / len,
            uy: dy / len,
        };
    }

    let mut t = f64::INFINITY;
    if dx > 0.0 {
        t = t.min((b.right - ax) / dx);
    } else if dx < 0.0 {
        t = t.min((b.left - ax) / dx);
    }
    if dy > 0.0 {
        t = t.min((b.bottom - ay) / dy);
    } else if dy < 0.0 {
        t = t.min((b.top - ay) / dy);
    }

    if !t.is_finite() || t < 0.0 {
        t = 0.0;
    }

    PerimeterExit {
        x: ax + dx * t,
        y: ay + dy * t,
        ux: dx / len,
        uy: dy / len,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArrowEndpoints {
    pub start: Point,
    pub end: Point,
}

pub fn arrow_endpoints(
    start: ArrowAnchor,
    end: ArrowAnchor,
    waypoints: &[Point],
) -> ArrowEndpoints {
    let a_target = waypoints
        .first()
        .copied()
        .unwrap_or(Point::new(end.x, end.y));
    let b_target = waypoints
        .last()
        .copied()
        .unwrap_or(Point::new(start.x, start.y));

    let a = perimeter_exit(start, a_target);
    let b = perimeter_exit(end, b_target);

    let room = |from: Point, to: Point| -> f64 { 0.0f64.max(from.distance_to(to) - MIN_ARROW_LEN) };

    let (m_start, m_end) = if !waypoints.is_empty() {
        let first_wp = waypoints[0];
        let last_wp = waypoints[waypoints.len() - 1];
        let ms = ANCHOR_MARGIN.min(room(Point::new(a.x, a.y), first_wp));
        let me = ANCHOR_MARGIN.min(room(Point::new(b.x, b.y), last_wp));
        (ms, me)
    } else {
        let half = room(Point::new(a.x, a.y), Point::new(b.x, b.y)) / 2.0;
        let ms = ANCHOR_MARGIN.min(half);
        (ms, ms)
    };

    ArrowEndpoints {
        start: Point::new(a.x + a.ux * m_start, a.y + a.uy * m_start),
        end: Point::new(b.x + b.ux * m_end, b.y + b.uy * m_end),
    }
}

/// **D'un nœud à ce qui le contient** (fiche 245) : viser le milieu du contenant menait le bout
/// au bord d'en face, et la flèche retraversait son propre nœud. Le contenant se vise alors au
/// bord **le plus proche** du contenu, droit devant lui, une marge en deçà. Un bord trop près pour
/// qu'une flèche s'y voie entre ses deux marges cède à un autre ; si aucun ne le permet, au plus
/// loin.
pub fn de_l_interieur(depart: ArrowAnchor, arrivee: ArrowAnchor) -> (ArrowAnchor, ArrowAnchor) {
    let (Some(a), Some(b)) = (depart.box_rect, arrivee.box_rect) else {
        return (depart, arrivee);
    };
    let contient = |o: AnchorBox, i: AnchorBox| {
        o != i && o.left <= i.left && i.right <= o.right && o.top <= i.top && i.bottom <= o.bottom
    };
    if contient(b, a) {
        (depart, bord_le_plus_proche(depart, a, b))
    } else if contient(a, b) {
        (bord_le_plus_proche(arrivee, b, a), arrivee)
    } else {
        (depart, arrivee)
    }
}

/// Le point que le contenu `dedans`, visé en `ancre`, désigne sur le bord de `dehors`.
fn bord_le_plus_proche(ancre: ArrowAnchor, dedans: AnchorBox, dehors: AnchorBox) -> ArrowAnchor {
    let cotes = [
        (
            dedans.left - dehors.left,
            (dehors.left, ancre.y),
            (1.0, 0.0),
        ),
        (
            dehors.right - dedans.right,
            (dehors.right, ancre.y),
            (-1.0, 0.0),
        ),
        (dedans.top - dehors.top, (ancre.x, dehors.top), (0.0, 1.0)),
        (
            dehors.bottom - dedans.bottom,
            (ancre.x, dehors.bottom),
            (0.0, -1.0),
        ),
    ];
    let visible = |c: &&(f64, (f64, f64), (f64, f64))| c.0 > 2.0 * ANCHOR_MARGIN + MIN_ARROW_LEN;
    let (place, (x, y), (ux, uy)) = *(cotes.iter())
        .filter(visible)
        .min_by(|p, q| p.0.total_cmp(&q.0))
        .or_else(|| cotes.iter().max_by(|p, q| p.0.total_cmp(&q.0)))
        .expect("quatre côtés");
    let marge = ANCHOR_MARGIN.min(place / 2.0);
    ArrowAnchor::point(x + ux * marge, y + uy * marge)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(x: f64, y: f64, w: f64, h: f64) -> ArrowAnchor {
        ArrowAnchor {
            x: x + w / 2.0,
            y: y + h / 2.0,
            box_rect: Some(AnchorBox {
                left: x,
                right: x + w,
                top: y,
                bottom: y + h,
            }),
            passage: false,
        }
    }

    #[test]
    fn test_arrow_endpoints_exit_facing_side() {
        let a = note(0.0, 0.0, 200.0, 100.0);
        let b = note(0.0, 500.0, 200.0, 100.0);
        let endpoints = arrow_endpoints(a, b, &[]);
        assert!(endpoints.start.y > 100.0); // sort par le bas de A (y=100)
        assert!(endpoints.end.y < 500.0); // au-dessus du haut de B (y=500)
        assert!((endpoints.start.x - 100.0).abs() < 1e-6);
        assert!((endpoints.end.x - 100.0).abs() < 1e-6);
    }

    #[test]
    fn test_arrow_never_inverts() {
        // Deux notes très proches : gap = 2px
        let a = note(0.0, 0.0, 200.0, 100.0);
        let b = note(0.0, 102.0, 200.0, 100.0);
        let endpoints = arrow_endpoints(a, b, &[]);
        // La start reste au-dessus de end
        assert!(endpoints.start.y <= endpoints.end.y);
    }

    fn pres(a: &PerimeterExit, x: f64, y: f64) {
        assert!(
            (a.x - x).abs() < 1e-9 && (a.y - y).abs() < 1e-9,
            "{a:?} contre ({x}, {y})"
        );
    }

    fn centre() -> ArrowAnchor {
        note(0.0, 0.0, 200.0, 100.0)
    }

    #[test]
    fn test_perimeter_exit_par_chaque_cote_et_en_diagonale() {
        let e = perimeter_exit(centre(), Point::new(300.0, 50.0));
        pres(&e, 200.0, 50.0);
        assert_eq!((e.ux, e.uy), (1.0, 0.0));
        pres(
            &perimeter_exit(centre(), Point::new(-100.0, 50.0)),
            0.0,
            50.0,
        );
        pres(
            &perimeter_exit(centre(), Point::new(100.0, -100.0)),
            100.0,
            0.0,
        );
        pres(
            &perimeter_exit(centre(), Point::new(100.0, 200.0)),
            100.0,
            100.0,
        );
        let d = perimeter_exit(centre(), Point::new(300.0, 150.0));
        pres(&d, 200.0, 100.0);
        let n = 5.0_f64.sqrt();
        assert!((d.ux - 2.0 / n).abs() < 1e-9 && (d.uy - 1.0 / n).abs() < 1e-9);
    }

    #[test]
    fn test_perimeter_exit_sans_direction_ou_depuis_l_exterieur_reste_sur_l_ancre() {
        let e = perimeter_exit(centre(), Point::new(100.0, 50.0));
        pres(&e, 100.0, 50.0);
        assert_eq!(
            (e.ux, e.uy),
            (0.0, 0.0),
            "cible sur l'ancre : pas de direction"
        );
        // Une ancre hors de sa boîte, qui s'en éloigne : t < 0, elle ne recule pas.
        let dehors = ArrowAnchor {
            x: 300.0,
            ..centre()
        };
        pres(
            &perimeter_exit(dehors, Point::new(400.0, 50.0)),
            300.0,
            50.0,
        );
    }

    #[test]
    fn test_perimeter_exit_au_passage_garde_la_hauteur_et_le_cote_strict() {
        let p = centre().au_passage();
        let e = perimeter_exit(p, Point::new(400.0, 150.0));
        pres(&e, 200.0, 50.0);
        let n = (200.0_f64 * 200.0 + 100.0 * 100.0).sqrt();
        assert!((e.ux - 200.0 / n).abs() < 1e-9 && (e.uy - 100.0 / n).abs() < 1e-9);
        pres(&perimeter_exit(p, Point::new(-200.0, 150.0)), 0.0, 50.0);
        // Pile au bord : ce n'est pas « à côté », la sortie est celle du périmètre.
        pres(&perimeter_exit(p, Point::new(200.0, 150.0)), 150.0, 100.0);
        pres(&perimeter_exit(p, Point::new(0.0, 150.0)), 50.0, 100.0);
    }

    #[test]
    fn test_la_marge_d_une_fleche_courte_est_ce_qui_reste_apres_le_minimum() {
        let a = note(0.0, 0.0, 200.0, 100.0);
        let b = note(0.0, 110.0, 200.0, 100.0);
        let e = arrow_endpoints(a, b, &[]);
        assert!(
            (e.start.y - 103.0).abs() < 1e-9 && (e.end.y - 107.0).abs() < 1e-9,
            "{e:?}"
        );
    }

    #[test]
    fn test_de_l_interieur_vise_le_bord_le_plus_proche_une_marge_en_deca() {
        let dehors = note(0.0, 0.0, 1000.0, 1000.0);
        let dedans = note(400.0, 300.0, 100.0, 100.0);
        let (d, a) = de_l_interieur(dedans, dehors);
        assert_eq!(d, dedans);
        assert_eq!((a.x, a.y), (450.0, 12.0));
        let (a2, d2) = de_l_interieur(dehors, dedans);
        assert_eq!((a2.x, a2.y), (450.0, 12.0));
        assert_eq!(d2, dedans);
        // Un bord trop près (20 ≤ 2·12 + 4) cède au suivant.
        let serre = note(20.0, 300.0, 100.0, 100.0);
        let (_, a) = de_l_interieur(serre, dehors);
        assert_eq!((a.x, a.y), (70.0, 12.0));
        // Aucun ne le permet : le plus loin, une demi-place en deçà.
        let petit = note(0.0, 0.0, 100.0, 100.0);
        let plein = note(5.0, 10.0, 80.0, 80.0);
        let (_, a) = de_l_interieur(plein, petit);
        assert_eq!((a.x, a.y), (92.5, 50.0));
    }

    /// Le contenu de 100 × `h` en `(x, y)` dans un contenant de 1000 × 1000 décalé de (100, 100) :
    /// ce que la flèche vise sur le contenant — décalé pour que chaque soustraction compte.
    fn vise(x: f64, y: f64, h: f64) -> (f64, f64) {
        let dehors = note(100.0, 100.0, 1000.0, 1000.0);
        let dedans = note(x, y, 100.0, h);
        let (_, a) = de_l_interieur(dedans, dehors);
        (a.x, a.y)
    }

    #[test]
    fn test_de_l_interieur_choisit_chaque_cote_par_sa_vraie_distance() {
        // Gauche : 60 d'écart, contre 200 en haut.
        assert_eq!(vise(160.0, 300.0, 100.0), (112.0, 350.0));
        // Haut : 60 d'écart, contre 200 à gauche.
        assert_eq!(vise(300.0, 160.0, 100.0), (350.0, 112.0));
        // Bas : 50 d'écart (le contenu s'arrête à 1050, le contenant à 1100).
        assert_eq!(vise(300.0, 1000.0, 50.0), (350.0, 1088.0));
        // Droite : 50 d'écart (1100 − 1050).
        assert_eq!(vise(950.0, 300.0, 100.0), (1088.0, 350.0));
    }

    #[test]
    fn test_un_bord_a_la_limite_des_deux_marges_cede_au_suivant() {
        // 2·12 + 4 = 28 : à 28 d'écart, la flèche ne se voit pas entre ses marges ; à 29, si.
        assert_eq!(vise(128.0, 300.0, 100.0), (178.0, 112.0));
        assert_eq!(vise(129.0, 300.0, 100.0), (112.0, 350.0));
    }
}
