//! RESIZE-4 — redimensionner depuis le centre (sa note du 27/11, `text-n3rk-2536`) : le bord
//! d'en face suit en miroir, le centre ne bouge pas, et les règles du geste (le minimum, le
//! rapport d'une image, l'aimant) tiennent comme depuis l'ancre.

use glucose_core::groupe::{echelle_du_centre, Transformation};
use glucose_core::resize::{depuis_le_centre, resize_rect, Handle, ResizeRule};
use glucose_core::smart_align::AlignRect;

const START: AlignRect = AlignRect {
    left: 100.0,
    top: 200.0,
    width: 300.0,
    height: 200.0,
};
const CENTRE: (f64, f64) = (250.0, 300.0);

const TOUTES: [Handle; 8] = [
    Handle::TopLeft,
    Handle::Top,
    Handle::TopRight,
    Handle::Right,
    Handle::BottomRight,
    Handle::Bottom,
    Handle::BottomLeft,
    Handle::Left,
];

fn libre() -> ResizeRule {
    ResizeRule {
        min_width: 10.0,
        min_height: 10.0,
        keep_aspect: false,
    }
}

fn image() -> ResizeRule {
    ResizeRule {
        keep_aspect: true,
        ..libre()
    }
}

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn centre(r: AlignRect) -> (f64, f64) {
    (r.left + r.width / 2.0, r.top + r.height / 2.0)
}

fn bords(r: AlignRect) -> (f64, f64, f64, f64) {
    (r.left, r.top, r.left + r.width, r.top + r.height)
}

#[test]
fn resize_4_le_bord_tire_reste_ou_la_main_l_a_mis_et_l_autre_le_reflete() {
    for h in TOUTES {
        let tiree = resize_rect(START, h, (30.0, 20.0), libre());
        let r = depuis_le_centre(START, h, tiree, libre());
        let (c, t) = (centre(r), bords(tiree));
        assert!(
            approx(c.0, CENTRE.0) && approx(c.1, CENTRE.1),
            "{h:?} : le centre a bougé"
        );
        let (l, haut, d, bas) = bords(r);
        if h.moves_left() {
            assert!(approx(l, t.0) && approx(d, 400.0 - 30.0), "{h:?} : gauche");
        }
        if h.moves_right() {
            assert!(approx(d, t.2) && approx(l, 100.0 - 30.0), "{h:?} : droite");
        }
        if h.moves_top() {
            assert!(
                approx(haut, t.1) && approx(bas, 400.0 - 20.0),
                "{h:?} : haut"
            );
        }
        if h.moves_bottom() {
            assert!(
                approx(bas, t.3) && approx(haut, 200.0 - 20.0),
                "{h:?} : bas"
            );
        }
        if !h.moves_left() && !h.moves_right() {
            assert!(approx(r.width, START.width), "{h:?} : la largeur a changé");
        }
        if !h.moves_top() && !h.moves_bottom() {
            assert!(
                approx(r.height, START.height),
                "{h:?} : la hauteur a changé"
            );
        }
    }
}

/// Un texte qu'on élargit par le côté reflue : sa hauteur, tenue d'en haut par l'ancre, se
/// recentre — il grandit des deux côtés.
#[test]
fn resize_4_l_axe_que_la_poignee_ne_touche_pas_garde_son_etendue_recentree() {
    let tiree = AlignRect::new(100.0, 200.0, 280.0, 260.0);
    let r = depuis_le_centre(START, Handle::Right, tiree, libre());
    assert!(approx(r.height, 260.0));
    assert!(approx(r.top, 300.0 - 130.0));
    assert!(approx(r.width, 260.0), "la droite à 380, la gauche à 120");
}

#[test]
fn resize_4_passer_le_centre_s_arrete_au_minimum_sans_se_retourner() {
    let tiree = resize_rect(START, Handle::Right, (-400.0, 0.0), libre());
    let r = depuis_le_centre(START, Handle::Right, tiree, libre());
    assert!(approx(r.width, 10.0) && r.width > 0.0);
    assert!(approx(centre(r).0, CENTRE.0));
}

#[test]
fn resize_4_un_coin_d_image_garde_son_rapport_et_son_minimum_par_le_meme_facteur() {
    let tiree = resize_rect(START, Handle::BottomRight, (60.0, 7.0), image());
    let r = depuis_le_centre(START, Handle::BottomRight, tiree, image());
    assert!(approx(r.width / r.height, 1.5), "rapport perdu : {r:?}");
    assert!(r.width > START.width);
    assert!(approx(centre(r).0, CENTRE.0) && approx(centre(r).1, CENTRE.1));

    let regle = ResizeRule {
        min_width: 90.0,
        ..image()
    };
    let tiree = resize_rect(START, Handle::TopLeft, (400.0, 400.0), regle);
    let r = depuis_le_centre(START, Handle::TopLeft, tiree, regle);
    assert!(approx(r.width, 90.0) && approx(r.height, 60.0), "{r:?}");
}

#[test]
fn resize_4_un_groupe_s_agrandit_autour_de_son_centre() {
    match echelle_du_centre(START, Handle::BottomRight, (30.0, 20.0)) {
        Transformation::Echelle { facteur, ancre } => {
            assert!(approx(facteur, 360.0 / 300.0), "facteur {facteur}");
            assert!(approx(ancre.0, CENTRE.0) && approx(ancre.1, CENTRE.1));
        }
        autre => panic!("une échelle attendue, pas {autre:?}"),
    }
}
