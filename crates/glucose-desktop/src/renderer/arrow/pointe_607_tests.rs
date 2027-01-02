//! **Le sens d'une flèche se lit** (🐞 607) : un inconnu n'a vu qu'un petit rond, et ne savait pas d'où partait le lien.

use super::*;
use glucose_core::arrow::trace::morceaux;

fn fleche(points: &[(f64, f64)], selectionnee: bool) -> Fleche {
    Fleche {
        morceaux: morceaux(points, false),
        teintes: aspect::teintes((237, 94, 94), (94, 94, 237)),
        epaisseur: aspect::EPAISSEUR,
        selectionnee,
        en_lumiere: true,
        presence: 1.0,
        estompe: 1.0,
        double_sens: false,
    }
}

fn vue(z: f64) -> Viewport {
    Viewport {
        x: 0.0,
        y: 0.0,
        scale: z,
    }
}

/// À toute échelle, choisie ou non, la pointe se détache du trait et reste dans la moitié de la flèche.
#[test]
fn pointe_607_elle_se_lit_a_toute_taille() {
    for z in [0.05, 0.2, 0.5, 1.0, 3.0, 20.0] {
        for a_l_ecran in [24.0, 60.0, 400.0] {
            for choisie in [false, true] {
                let long = a_l_ecran / z;
                let f = fleche(&[(0.0, 0.0), (long, 0.0)], choisie);
                let pointes = f.pointes(&vue(z), WorldScale::new(z, 1.0));
                let [[haut, bas]] = pointes[..] else {
                    panic!("{} pointes", pointes.len());
                };
                for [x, y, bx, by] in [haut, bas] {
                    assert!((x - a_l_ecran).abs() < 1e-6 && y.abs() < 1e-6, "au bout");
                    let longueur = (bx - x).hypot(by - y);
                    assert!(longueur >= 8.9, "{longueur} px à {z}, {a_l_ecran} px");
                    assert!(longueur <= a_l_ecran / 2.0 + 1e-6);
                    assert!(bx < x, "elle s'ouvre vers l'arrière");
                    assert!(by.abs() >= 4.4, "elle s'écarte du trait de {} px", by.abs());
                }
                assert!(haut[3] * bas[3] < 0.0, "un trait de chaque côté");
            }
        }
    }
}

/// Une courbe qui arrive par le haut a sa pointe tournée vers le bas : elle suit le trait, pas la ligne droite entre les deux bouts.
#[test]
fn pointe_607_elle_suit_la_courbe() {
    let mut f = fleche(&[(0.0, 0.0), (1.0, 0.0)], false);
    f.morceaux = vec![Morceau::Courbe {
        de: (0.0, 0.0),
        c1: (200.0, 0.0),
        c2: (200.0, 0.0),
        a: (200.0, 200.0),
    }];
    let pointes = f.pointes(&vue(1.0), WorldScale::new(1.0, 1.0));
    for [_, y, _, by] in pointes[0] {
        assert!(by < y - 5.0, "elle s'ouvre vers le haut");
    }
}
