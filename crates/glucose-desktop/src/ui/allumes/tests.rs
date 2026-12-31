//! ALLUME-1 : les ronds disent où est tout ce qu'on ne voit pas, sans en perdre un seul.

use super::*;

const VUE: [f32; 4] = [0.0, 78.0, 1440.0, 900.0];
const TOUR: [f32; 4] = [22.0, 150.0, 1418.0, 878.0];

/// Une vue à l'échelle 1, son coin à l'origine : le monde est l'écran.
fn nue() -> Viewport {
    Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    }
}

/// Des nœuds de 100 × 40, leur centre là.
fn noeuds(centres: &[(f64, f64)]) -> Vec<(Id, Rect)> {
    (centres.iter().enumerate())
        .map(|(i, (x, y))| (format!("n{i}"), Rect::new(x - 50.0, y - 20.0, 100.0, 40.0)))
        .collect()
}

/// **Chacun dans sa direction** : à droite, en bas, à gauche, en haut ; celui qu'on voit n'a pas de rond.
#[test]
fn allume_714_chaque_rond_est_du_bon_cote() {
    let (mx, my) = (720.0, 514.0);
    let loin = [
        (9000.0, my),
        (mx, 9000.0),
        (-9000.0, my),
        (mx, -9000.0),
        (mx, my),
    ];
    let mut vus: Vec<(f32, f32, usize, Id)> = ronds(&noeuds(&loin), &nue(), VUE, TOUR)
        .into_iter()
        .map(|r| (r.centre.0.round(), r.centre.1.round(), r.nombre, r.vers))
        .collect();
    vus.sort_by(|a, b| a.3.cmp(&b.3));
    let voulus = [
        (1418.0, 514.0, 1, "n0".to_string()),
        (720.0, 878.0, 1, "n1".to_string()),
        (22.0, 514.0, 1, "n2".to_string()),
        (720.0, 150.0, 1, "n3".to_string()),
    ];
    assert_eq!(vus, voulus);
}

/// **Des voisins n'en font qu'un, et il mène au plus proche** — de part et d'autre du coin où le tour
/// commence aussi : là, le premier et le dernier de la liste se touchent.
#[test]
fn allume_714_les_voisins_n_en_font_qu_un() {
    let a_droite = noeuds(&[(9000.0, 514.0), (4000.0, 520.0), (7000.0, 500.0)]);
    let r = ronds(&a_droite, &nue(), VUE, TOUR);
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!((r[0].nombre, r[0].vers.as_str()), (3, "n1"));

    // Le coin haut gauche du tour, vu du milieu : un peu au-dessus de la diagonale, un peu au-dessous.
    let au_coin = noeuds(&[(-6200.0, -3150.0), (-6200.0, -3050.0)]);
    let r = ronds(&au_coin, &nue(), VUE, TOUR);
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(r[0].nombre, 2);
}

/// **La somme fait le total** : à toute échelle, où que soit la vue, chaque nœud se voit ou se compte dans un
/// rond, une fois. Seize ronds au plus, tous sur le tour, jamais deux au même endroit.
#[test]
fn allume_714_aucun_ne_se_perd() {
    let mut graine = 714_u64;
    let mut hasard = |max: f64| {
        graine = graine
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (graine >> 33) as f64 / f64::from(1_u32 << 31) * max
    };
    let (mut pleins, mut seuls) = (0, 0);
    for essai in 0..400 {
        let combien = 1 + hasard(if essai % 2 == 0 { 6.0 } else { 300.0 }) as usize;
        let centres: Vec<(f64, f64)> = (0..combien)
            .map(|_| (hasard(40_000.0) - 20_000.0, hasard(40_000.0) - 20_000.0))
            .collect();
        let vp = Viewport {
            x: hasard(4_000.0) - 2_000.0,
            y: hasard(4_000.0) - 2_000.0,
            scale: 0.02 + hasard(2.0),
        };
        let tous = noeuds(&centres);
        let vus = (tous.iter())
            .filter(|(_, r)| {
                let (x1, y1) = vp.vers_l_ecran((r.left, r.top));
                let (x2, y2) = vp.vers_l_ecran((r.right(), r.bottom()));
                x2 > 0.0 && x1 < 1440.0 && y2 > 78.0 && y1 < 900.0
            })
            .count();
        let r = ronds(&tous, &vp, VUE, TOUR);
        let comptes: usize = r.iter().map(|r| r.nombre).sum();
        assert_eq!(vus + comptes, combien, "essai {essai}");
        assert!(r.len() <= RONDS, "essai {essai} : {} ronds", r.len());
        for (i, a) in r.iter().enumerate() {
            let (x, y) = a.centre;
            let au_bord = (x - 22.0).abs() < 0.1
                || (x - 1418.0).abs() < 0.1
                || (y - 150.0).abs() < 0.1
                || (y - 878.0).abs() < 0.1;
            assert!(au_bord, "essai {essai} : {a:?}");
            for b in &r[..i] {
                let ecart = (x - b.centre.0).hypot(y - b.centre.1);
                assert!(ecart > 2.0 * RAYON, "essai {essai} : {a:?} sur {b:?}");
            }
        }
        pleins += usize::from(r.len() > 7);
        seuls += usize::from(r.len() == 1);
    }
    assert!(pleins > 0 && seuls > 0, "aveugle : {pleins} et {seuls}");
}

/// **Un écran sans place n'a pas de rond**, plutôt qu'un rond n'importe où.
#[test]
fn allume_714_sans_place_pas_de_rond() {
    let loin = noeuds(&[(9000.0, 0.0)]);
    assert!(ronds(&loin, &nue(), VUE, [22.0, 150.0, 20.0, 878.0]).is_empty());
}

/// **La phrase compte juste**, au singulier comme au pluriel, et coupe un mot trop long.
#[test]
fn allume_714_ce_que_dit_la_phrase() {
    let (mot, reste) = dire("ranger", 25, 21);
    assert_eq!(mot, "« ranger » : 25 résultats");
    assert!(
        reste.starts_with("Dont 4 dans d'autres tableaux. "),
        "{reste}"
    );
    let (mot, reste) = dire("ranger", 1, 1);
    assert_eq!(mot, "« ranger » : 1 résultat");
    assert!(!reste.contains("Dont"), "{reste}");
    assert_eq!(dire("ranger", 0, 0).0, "« ranger » : plus aucun résultat");
    let (long, _) = dire(&"é".repeat(60), 2, 2);
    assert_eq!(
        long.chars().filter(|c| *c == 'é').count() - 1,
        SIGNES,
        "{long}"
    );
    assert!(long.contains('…'));
}
