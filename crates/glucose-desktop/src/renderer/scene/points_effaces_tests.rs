use super::*;

fn vue(scale: f64, x: f64, y: f64) -> Viewport {
    Viewport { scale, x, y }
}

/// **Un point s'efface si, et seulement si, son disque touche une boîte** : chaque point de l'écran, à trois échelles, sur des
/// boîtes dedans, à cheval sur chaque bord, et dehors.
#[test]
fn texte_nu_676_un_point_touche_s_efface_en_entier_et_lui_seul() {
    let boites = [
        ((100.3, 90.7), (260.1, 210.2)),
        ((-80.0, -50.0), (33.0, 41.0)),
        ((350.0, 250.0), (900.0, 900.0)),
        ((-500.0, 10.0), (-90.0, 90.0)),
        ((600.0, 10.0), (700.0, 90.0)),
    ];
    let (mut touches, mut vus) = (0, 0);
    for vp in [
        vue(1.0, 17.3, 91.6),
        vue(0.37, -240.5, 60.2),
        vue(2.5, 3.0, -7.0),
    ] {
        let taille = (400, 300);
        let (pas, rayon, _) = grid_params(&vp).expect("une grille");
        let marge = f64::from(rayon) + 0.5;
        let mut effaces = PointsEffaces::aucun(&vp, taille);
        for (coin, fin) in boites {
            effaces.effacer(coin, fin);
        }
        for i in -40..40 {
            for j in -40..40 {
                let (x, y) = vp.vers_l_ecran((f64::from(i) * pas, f64::from(j) * pas));
                if x < -marge || y < -marge || x > 400.0 + marge || y > 300.0 + marge {
                    continue;
                }
                let touche = boites.iter().any(|&((g, h), (d, b))| {
                    x >= g - marge && x <= d + marge && y >= h - marge && y <= b + marge
                });
                assert_eq!(effaces.efface((x, y)), touche, "({x}, {y}) à {}", vp.scale);
                touches += u32::from(touche);
                vus += 1;
            }
        }
    }
    assert!(touches > 20 && vus > touches + 20, "{touches} sur {vus}");
}

/// Sans grille, ou sans boîte à l'écran, rien ne part vers la carte graphique.
#[test]
fn texte_nu_676_rien_a_effacer_ne_coute_rien() {
    let mut effaces = PointsEffaces::aucun(&vue(1.0, 0.0, 0.0), (400, 300));
    effaces.effacer((500.0, 0.0), (900.0, 50.0));
    effaces.effacer((-900.0, 0.0), (-500.0, 50.0));
    assert_eq!(effaces.pour_la_carte(), (0, &[][..]));
    assert!(!PointsEffaces::aucun(&vue(0.01, 0.0, 0.0), (400, 300)).a_une_grille());
    let geant = PointsEffaces::aucun(&vue(1.0, 0.0, 0.0), (100_000, 100_000));
    assert!(
        !geant.a_une_grille(),
        "plus de points qu'une carte n'en tient"
    );
}
