//! 🐞 140 : deux flèches dans le même couloir ne partagent aucun trait (fiche 381).

use super::*;

/// Un bloc de x = 10 à 110, y = 0 à 50 : ses coins gonflés de l'`ECART`, en haut.
const HG: Point = (10.0 - ECART, -ECART);
const HD: Point = (110.0 + ECART, -ECART);
/// Son coin gonflé en bas à droite.
const BD: Point = (110.0 + ECART, 50.0 + ECART);

fn ecartes(chemins: &[Vec<Point>]) -> Vec<Vec<Point>> {
    let c: Vec<Chemin<'_>> = chemins
        .iter()
        .map(|p| Chemin {
            points: p,
            coudes: &[],
        })
        .collect();
    ecarter(&c)
        .into_iter()
        .zip(chemins)
        .map(|(e, p)| e.unwrap_or_else(|| p.clone()))
        .collect()
}

/// Deux segments portés par la même droite qui se chevauchent : un trait commun.
fn trait_commun(a: &[Point], b: &[Point]) -> bool {
    a.windows(2).any(|s| {
        b.windows(2).any(|t| {
            let u = unite(s[0], s[1]);
            let sur_la_droite = |p: Point| croix(u, (p.0 - s[0].0, p.1 - s[0].1)).abs() < 0.5;
            let (a0, a1) = (point(u, s[0]), point(u, s[1]));
            let (b0, b1) = (point(u, t[0]), point(u, t[1]));
            sur_la_droite(t[0])
                && sur_la_droite(t[1])
                && a0.max(a1).min(b0.max(b1)) - a0.min(a1).max(b0.min(b1)) > 0.5
        })
    })
}

/// Deux lignes brisées se croisent-elles (hors de leurs bouts communs) ?
fn se_croisent(a: &[Point], b: &[Point]) -> bool {
    let coupe = |p: Point, q: Point, r: Point, s: Point| {
        let d =
            |o: Point, x: Point, y: Point| croix((x.0 - o.0, x.1 - o.1), (y.0 - o.0, y.1 - o.1));
        d(p, q, r) * d(p, q, s) < 0.0 && d(r, s, p) * d(r, s, q) < 0.0
    };
    a.windows(2)
        .any(|s| b.windows(2).any(|t| coupe(s[0], s[1], t[0], t[1])))
}

/// **La scène de sa capture** : deux flèches de gauche à droite passent au-dessus du même bloc,
/// par ses deux mêmes coins. Écartées, elles n'ont plus aucun trait commun, leurs voies sont à
/// l'`ECART` l'une de l'autre, et elles ne se croisent pas : la plus basse à ses deux bouts
/// prend la voie du bas.
#[test]
fn bug_140_deux_fleches_du_meme_couloir_n_ont_aucun_trait_commun() {
    let haute = vec![(-50.0, 10.0), HG, HD, (170.0, 10.0)];
    let basse = vec![(-50.0, 40.0), HG, HD, (170.0, 40.0)];
    assert!(trait_commun(&haute, &basse), "la scène les superpose");
    let e = ecartes(&[haute.clone(), basse.clone()]);
    assert!(!trait_commun(&e[0], &e[1]), "{e:?}");
    assert!(!se_croisent(&e[0], &e[1]), "{e:?}");
    let y = |c: &[Point]| (c[1].1 + c[2].1) / 2.0;
    assert!((y(&e[1]) - y(&e[0]) - ECART).abs() < 1e-9, "{e:?}");
    assert!(
        y(&e[0]) < -ECART && y(&e[1]) > -ECART,
        "centrées sur le chemin le plus court"
    );
    for c in &e {
        assert!(
            (c[1].1 - c[2].1).abs() < 1e-9,
            "le couloir reste droit : {c:?}"
        );
    }
    // L'ordre des chemins donnés ne change rien.
    let inverse = ecartes(&[basse, haute]);
    assert_eq!((&inverse[1], &inverse[0]), (&e[0], &e[1]));
}

/// **Un couloir de deux tronçons** — le haut du bloc, puis son flanc droit : le même ordre vaut
/// sur les deux, rien ne se croise au coin qui les sépare. La flèche du dehors l'est à ses deux
/// bouts (deux flèches qui changeraient de côté se croiseraient forcément).
#[test]
fn bug_140_un_couloir_qui_tourne_garde_l_ordre_de_ses_voies() {
    let dehors = vec![(-50.0, 10.0), HG, HD, BD, (170.0, 120.0)];
    let dedans = vec![(-50.0, 30.0), HG, HD, BD, (130.0, 120.0)];
    let e = ecartes(&[dehors, dedans]);
    assert!(!trait_commun(&e[0], &e[1]), "{e:?}");
    assert!(!se_croisent(&e[0], &e[1]), "{e:?}");
}

/// **Trois dans le même couloir** : la largeur de l'`ECART` se partage, voies à sa moitié.
#[test]
fn bug_140_trois_voies_se_partagent_l_ecart() {
    let c: Vec<Vec<Point>> = [10.0, 25.0, 40.0]
        .iter()
        .map(|&y| vec![(-50.0, y), HG, HD, (170.0, y)])
        .collect();
    let e = ecartes(&c);
    let mut y: Vec<f64> = e.iter().map(|c| c[1].1).collect();
    y.sort_by(f64::total_cmp);
    for paire in y.windows(2) {
        assert!((paire[1] - paire[0] - ECART / 2.0).abs() < 1e-9, "{y:?}");
    }
    for (i, a) in e.iter().enumerate() {
        for b in &e[i + 1..] {
            assert!(!trait_commun(a, b) && !se_croisent(a, b), "{e:?}");
        }
    }
}

/// **Les bouts et les coudes ne bougent pas** ; un chemin qui ne partage rien reste tel quel.
#[test]
fn bug_140_les_bouts_et_les_coudes_restent() {
    let a = vec![(-50.0, 10.0), HG, HD, (170.0, 10.0)];
    let b = vec![(-50.0, 40.0), HG, HD, (170.0, 40.0)];
    let seul = vec![(0.0, 500.0), (50.0, 450.0), (100.0, 500.0)];
    let coudes = [HD];
    let c = [
        Chemin {
            points: &a,
            coudes: &[],
        },
        Chemin {
            points: &b,
            coudes: &coudes,
        },
        Chemin {
            points: &seul,
            coudes: &[],
        },
    ];
    let e = ecarter(&c);
    let (ea, eb) = (
        e[0].as_ref().expect("écartée"),
        e[1].as_ref().expect("écartée"),
    );
    assert_eq!((ea[0], ea[3], eb[0], eb[3]), (a[0], a[3], b[0], b[3]));
    assert_eq!(eb[2], HD, "le coude de la main reste");
    assert!(e[2].is_none(), "seule, elle ne bouge pas");
}

/// **Deux flèches parcourues en sens contraires** partagent aussi le couloir : l'une va de
/// gauche à droite, l'autre revient.
#[test]
fn bug_140_deux_sens_contraires_s_ecartent_aussi() {
    let aller = vec![(-50.0, 10.0), HG, HD, (170.0, 10.0)];
    let retour = vec![(170.0, 40.0), HD, HG, (-50.0, 40.0)];
    let e = ecartes(&[aller, retour]);
    assert!(!trait_commun(&e[0], &e[1]), "{e:?}");
    assert!(!se_croisent(&e[0], &e[1]), "{e:?}");
}

/// **Même arrivée** : en avant, rien ne les sépare ; c'est d'où elles viennent qui range leurs
/// voies — la flèche venue d'en haut garde le haut, quel que soit l'ordre des chemins donnés.
#[test]
fn bug_140_meme_arrivee_l_ordre_vient_du_depart() {
    let du_bas = vec![(-50.0, 40.0), HG, HD, (170.0, 25.0)];
    let du_haut = vec![(-50.0, 10.0), HG, HD, (170.0, 25.0)];
    let e = ecartes(&[du_bas, du_haut]);
    assert!(!trait_commun(&e[0], &e[1]), "{e:?}");
    assert!(!se_croisent(&e[0], &e[1]), "{e:?}");
    assert!(
        e[1][1].1 < e[0][1].1,
        "celle d'en haut a la voie du haut : {e:?}"
    );
}

/// **Même départ** : en arrière, rien ne les sépare ; c'est où elles vont qui range leurs voies.
#[test]
fn bug_140_meme_depart_l_ordre_vient_de_l_arrivee() {
    let vers_le_bas = vec![(-50.0, 25.0), HG, HD, (170.0, 40.0)];
    let vers_le_haut = vec![(-50.0, 25.0), HG, HD, (170.0, 10.0)];
    let e = ecartes(&[vers_le_bas, vers_le_haut]);
    assert!(!trait_commun(&e[0], &e[1]), "{e:?}");
    assert!(!se_croisent(&e[0], &e[1]), "{e:?}");
    assert!(
        e[1][2].1 < e[0][2].1,
        "celle qui monte a la voie du haut : {e:?}"
    );
}

/// **Le coût d'une répartition** sur un tableau plus chargé que la carte de Wikipédia (1 128
/// liens) : deux mille chemins de six points, qui se partagent les coins d'une grille de blocs.
/// Elle se refait au plus une fois par image : elle doit tenir loin sous la milliseconde-image.
#[test]
#[ignore = "banc de durée : se lance ici (`-- --ignored`), jamais dans la suite"]
fn banc_140_deux_mille_chemins() {
    let coin = |i: u64| ((i % 40) as f64 * 150.0, (i / 40 % 40) as f64 * 150.0);
    let chemins: Vec<Vec<Point>> = (0..2000u64)
        .map(|k| {
            let h = |n: u64| k.wrapping_mul(2654435761).wrapping_add(n * 40503) % 1600;
            let (a, b) = (h(1), h(2));
            let mut c = vec![(coin(a).0 - 70.0, coin(a).1 + 13.0)];
            c.extend([coin(a), coin(a + 1), coin(b), coin(b + 1)]);
            c.push((coin(b + 1).0 + 70.0, coin(b + 1).1 + 29.0));
            c
        })
        .collect();
    let c: Vec<Chemin<'_>> = (chemins.iter())
        .map(|p| Chemin {
            points: p,
            coudes: &[],
        })
        .collect();
    let debut = std::time::Instant::now();
    let mut ecartes = 0;
    for _ in 0..20 {
        ecartes = ecarter(&c).iter().flatten().count();
    }
    let une = debut.elapsed() / 20;
    println!("[banc 140] 2 000 chemins, {ecartes} écartés : {une:?} par répartition");
    assert!(ecartes > 0);
}
