//! La ligne la plus proche et le seuil (cargo-mutants) : l'égalité et le bord, au cordeau.
use super::*;

/// **À égale distance, la plus petite** : la réponse ne dépend pas de l'ordre des nœuds.
#[test]
fn a_egale_distance_la_plus_petite_ligne_l_emporte() {
    assert_eq!(plus_proche(&[0.0, 10.0], 5.0), Some(0.0));
    assert_eq!(plus_proche(&[0.0, 9.0], 5.0), Some(9.0));
    assert_eq!(plus_proche(&[], 5.0), None);
    assert_eq!(plus_proche(&[7.0], 5.0), Some(7.0));
}

/// **La première de mes lignes l'emporte à égalité**, et un écart pile au seuil n'aimante pas.
#[test]
fn la_premiere_des_miennes_l_emporte_et_le_seuil_est_strict() {
    let s = best_axis_snap(&[0.0, 20.0], &[3.0, 17.0], 8.0).unwrap();
    assert_eq!((s.delta, s.line), (3.0, 3.0));
    assert!(best_axis_snap(&[0.0], &[8.0], 8.0).is_none());
    assert!(best_axis_snap(&[0.0], &[7.5], 8.0).is_some());
}

/// **Une échelle nulle ne divise pas** : le seuil reste celui de l'écran.
#[test]
fn une_echelle_nulle_garde_le_seuil_de_l_ecran() {
    let nulle = SnapOptions {
        scale: 0.0,
        ..SnapOptions::default()
    };
    assert_eq!(nulle.seuil(), SNAP_SCREEN_PX);
    let double = SnapOptions {
        scale: 2.0,
        ..SnapOptions::default()
    };
    assert_eq!(double.seuil(), SNAP_SCREEN_PX / 2.0);
}

fn cible(left: f64, top: f64, width: f64, height: f64) -> AlignTarget {
    AlignTarget {
        id: String::new(),
        kind: AlignKind::Text,
        rect: AlignRect::new(left, top, width, height),
    }
}

/// **Le bord droit aimante aussi** : à 3 d'une ligne, seul lui s'y trouve.
#[test]
fn le_bord_droit_aimante_en_deplacement() {
    let rect = AlignRect::new(0.0, 0.0, 100.0, 50.0);
    let r = snap_move(
        rect,
        &[cible(103.0, 500.0, 10.0, 10.0)],
        SnapOptions::default(),
    );
    assert_eq!((r.dx, r.dy), (3.0, 0.0));
    assert_eq!(r.guides.x, Some(vec![103.0]));
}

/// **Tirer le bord gauche vers une ligne garde le bord droit en place** : la largeur devient
/// l'ancien bord droit moins la ligne.
#[test]
fn tirer_le_bord_gauche_garde_le_bord_droit() {
    let rect = AlignRect::new(100.0, 100.0, 100.0, 100.0);
    let r = snap_resize(
        rect,
        "l",
        &[cible(94.0, 500.0, 2.0, 2.0)],
        SnapOptions::default(),
        10.0,
        10.0,
    );
    assert_eq!((r.rect.left, r.rect.width), (96.0, 104.0));
    assert_eq!((r.rect.top, r.rect.height), (100.0, 100.0));
}

/// **Le bord du bas aimante aussi.**
#[test]
fn le_bord_du_bas_aimante_en_deplacement() {
    let rect = AlignRect::new(0.0, 0.0, 50.0, 100.0);
    let r = snap_move(
        rect,
        &[cible(500.0, 103.0, 10.0, 10.0)],
        SnapOptions::default(),
    );
    assert_eq!((r.dx, r.dy), (0.0, 3.0));
    assert_eq!(r.guides.y, Some(vec![103.0]));
}
