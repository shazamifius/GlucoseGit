//! **🐞 178 — le parcours d'une plage ne fait pas plus de tours qu'elle n'a de cases.**
//!
//! On compte les tours que l'index annonce ([`SpatialHash::tours_du_parcours`]), jamais une durée.

use super::grandes::CellRange;
use super::*;

/// Les tours qu'un geste coûte à l'index.
fn tours(sh: &mut SpatialHash, geste: impl FnOnce(&mut SpatialHash)) -> u64 {
    let avant = sh.tours_du_parcours();
    geste(sh);
    sh.tours_du_parcours() - avant
}

/// **Sans hauteur, démesurément large — et l'inverse** : à l'insertion, au déplacement, au
/// retrait et à la requête, aucun tour. Avant, 2³¹ par passage, pour ne rien rendre.
#[test]
fn test_178_une_plage_vide_ne_fait_aucun_tour() {
    let mut sh = SpatialHash::new(256.0);
    let boites = [
        (0.0, 0.0, 1e30, -500.0),
        (0.0, 0.0, -500.0, 1e30),
        (0.0, 0.0, f64::INFINITY, -1e15),
        (-1e30, 1e30, 1e30, -1e30),
    ];
    for (i, (a, b, c, d)) in boites.into_iter().enumerate() {
        let id = format!("n{i}");
        assert_eq!(
            tours(&mut sh, |sh| sh.insert(&id, a, b, c, d)),
            0,
            "insertion {i}"
        );
        assert_eq!(
            tours(&mut sh, |sh| {
                sh.update(&id, a + 1e3, b, c + 1e3, d);
            }),
            0,
            "déplacement {i}"
        );
        assert_eq!(
            tours(&mut sh, |sh| {
                sh.query_rect_refs(a, b, c, d, 0.0);
            }),
            0,
            "requête {i}"
        );
        assert_eq!(
            tours(&mut sh, |sh| {
                sh.remove(&id);
            }),
            0,
            "retrait {i}"
        );
    }
}

/// **Une plage saine rend les mêmes cases qu'avant, dans le même ordre**, en autant de tours
/// qu'elle a de cases.
#[test]
fn test_178_une_plage_saine_rend_les_memes_cases() {
    for (min_ci, min_cj, max_ci, max_cj) in [
        (0, 0, 0, 0),
        (-3, 2, 1, 5),
        (7, -9, 9, -9),
        (-2, -2, 60, 60),
    ] {
        let plage = CellRange {
            min_ci,
            min_cj,
            max_ci,
            max_cj,
        };
        let avant: Vec<(i32, i32)> = (min_ci..=max_ci)
            .flat_map(|ci| (min_cj..=max_cj).map(move |cj| (ci, cj)))
            .collect();
        assert_eq!(plage.cells().collect::<Vec<_>>(), avant, "{plage:?}");
        let mut sh = SpatialHash::new(1.0);
        let (a, b) = (f64::from(min_ci) + 0.5, f64::from(min_cj) + 0.5);
        let (c, d) = (f64::from(max_ci) + 0.5, f64::from(max_cj) + 0.5);
        let n = tours(&mut sh, |sh| sh.insert("x", a, b, c, d));
        assert_eq!(n, avant.len() as u64, "{plage:?}");
    }
}

/// **Une requête vide ne trouve rien, même un grand nœud** : la grille ne parcourt aucune case
/// d'une plage renversée, et les grands nœuds suivent la même loi (`recoupe`).
#[test]
fn test_178_une_plage_vide_ne_recoupe_aucun_grand_noeud() {
    let mut sh = SpatialHash::new(1.0);
    sh.insert("grand", -1e4, -1e4, 1e4, 1e4);
    assert!(sh
        .query_rect_refs(0.0, 0.0, 10.0, 10.0, 0.0)
        .contains("grand"));
    assert!(sh.query_rect_refs(0.0, 0.0, 10.0, -10.0, 0.0).is_empty());
    assert!(sh.query_rect_refs(0.0, 0.0, -10.0, 10.0, 0.0).is_empty());
}
