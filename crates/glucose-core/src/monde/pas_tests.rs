use super::*;
use crate::hasard::Hasard;

/// Au bord du monde, le pas est encore le plus petit écart qu'un nombre distingue : s'il grandit sans que le pas suive, tombe.
#[test]
fn pas_355_au_bord_du_monde_une_addition_est_encore_exacte() {
    let au_bord = |pas: f64| MONDE - pas;
    assert!(au_bord(PAS) < MONDE);
    assert_eq!(
        au_bord(PAS / 4.0),
        MONDE,
        "le pas est plus grand que le plus petit écart"
    );
    let mut h = Hasard::de(355);
    for _ in 0..10_000 {
        let mut n = || au_pas((h.reel() * 2.0 - 1.0) * MONDE);
        let (x, a, b) = (n() / 4.0, n() / 4.0, n() / 4.0);
        let (x, a, b) = (au_pas(x), au_pas(a), au_pas(b));
        assert_eq!(x + a + b, x + b + a);
        assert_eq!(x + a - a, x);
    }
}

/// **Cent mille glissers sur un vieux nœud**, reçus dans un ordre différent par deux appareils : leur écart reste sous le pas.
#[test]
fn pas_355_l_ecart_d_un_vieux_noeud_reste_sous_le_pas() {
    for graine in 0..8 {
        let mut h = Hasard::de(graine);
        let depart = h.reel() * 24_000.0;
        let (mut ici, mut la_bas, mut pire) = (depart, depart, 0.0_f64);
        for _ in 0..50_000 {
            // Il reste dans un canevas de la taille du sien.
            let mut d = || au_pas(h.reel() * 900.0 - if ici > 12_000.0 { 600.0 } else { 300.0 });
            let (a, b) = (d(), d());
            (ici, la_bas) = (ici + a + b, la_bas + b + a);
            pire = pire.max((ici - la_bas).abs());
        }
        assert!(pire < PAS, "graine {graine} : {pire:e}");
    }
}

/// Moins d'un pas : la place d'ici. Un pas ou plus : il a bougé, rien ne se touche. Le reste du nœud ne change jamais.
#[test]
fn pas_355_garder_les_decimales_ne_cache_aucun_geste() {
    let ici = Annotation::text("t", 10.1, 20.2, "ici");
    let mut proche = Annotation::text("t", 10.1 + PAS / 3.0, 20.2 - PAS / 3.0, "là-bas");
    proche.garder_les_decimales_de(&ici);
    assert_eq!(proche, Annotation::text("t", 10.1, 20.2, "là-bas"));
    let bouge = Annotation::text("t", 10.1 + 2.0 * PAS, 20.2, "ici");
    let mut lu = bouge.clone();
    lu.garder_les_decimales_de(&ici);
    assert_eq!(lu, bouge);
}
