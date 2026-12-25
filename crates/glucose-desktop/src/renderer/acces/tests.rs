//! Où se pose la marque d'une IA.

use super::*;

/// L'écran, sous un bandeau de 80.
const VISIBLE: Boite = (0.0, 80.0, 1000.0, 700.0);
const TAILLE: (f32, f32) = (200.0, HAUTEUR);

fn posee(membrane: Boite, rang: usize) -> Option<Boite> {
    placer(membrane, VISIBLE, (TAILLE, rang), 1.0)
}

/// **À cheval sur le pied de la membrane, à sa gauche**, la seconde sous la première ; jamais plus large que la membrane.
#[test]
fn acces_560_la_marque_est_au_pied_de_la_membrane() {
    let m = (100.0, 100.0, 400.0, 300.0);
    assert_eq!(posee(m, 0), Some((100.0, 388.0, 200.0, 24.0)));
    assert_eq!(posee(m, 1), Some((100.0, 416.0, 200.0, 24.0)));
    let etroite = (100.0, 100.0, 90.0, 300.0);
    assert_eq!(posee(etroite, 0), Some((100.0, 388.0, 90.0, 24.0)));
    assert_eq!(posee((100.0, 100.0, 63.0, 300.0), 0), None);
}

/// **Une membrane plus grande que l'écran montre encore sa marque**, au bord ; hors de l'écran, rien.
#[test]
fn acces_560_la_marque_reste_a_l_ecran_avec_sa_membrane() {
    let immense = (-3000.0, -3000.0, 9000.0, 9000.0);
    assert_eq!(posee(immense, 0), Some((4.0, 672.0, 200.0, 24.0)));
    assert_eq!(posee(immense, 1), Some((4.0, 644.0, 200.0, 24.0)));
    // Il n'en reste que le bord droit : la marque ne le dépasse pas.
    assert_eq!(
        posee((-350.0, 100.0, 400.0, 300.0), 0),
        Some((-150.0, 388.0, 200.0, 24.0))
    );
    for dehors in [
        (-500.0, 100.0, 400.0, 300.0),
        (1000.0, 100.0, 400.0, 300.0),
        (100.0, -300.0, 400.0, 300.0),
        (100.0, 700.0, 400.0, 300.0),
    ] {
        assert_eq!(posee(dehors, 0), None, "{dehors:?}");
    }
}

/// **Trop étroite, la marque garde la fin de l'adresse** : c'est elle qui dit chez qui l'on est.
#[test]
fn acces_560_la_marque_coupee_garde_la_fin_de_l_adresse() {
    let dix = |_| 10.0;
    assert_eq!(finir("meta.ai lit ici", 150.0, dix), "meta.ai lit ici");
    let piege = "claude.ai.pirate.example lit ici";
    assert_eq!(finir(piege, 160.0, dix), "…example lit ici");
    assert_eq!(finir(piege, 5.0, dix), "…");
}
