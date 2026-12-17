use super::*;

/// La plus grande distance d'un point de la courbe à la ligne brisée, sur un échantillonnage
/// bien plus fin que celle-ci.
fn ecart_maximal(m: &Morceau, brisee: &[Point]) -> f64 {
    let distance = |p: Point| {
        brisee
            .windows(2)
            .map(|s| crate::geometry::distance_to_segment(p, s[0], s[1]))
            .fold(f64::INFINITY, f64::min)
    };
    (0..=2000)
        .map(|k| distance(m.point(f64::from(k) / 2000.0)))
        .fold(0.0, f64::max)
}

/// **Aplatie, une courbe ne s'écarte nulle part de plus que la tolérance** — la promesse de
/// la formule de Wang, vérifiée sur une courbe ample et sur une courbe serrée.
#[test]
fn test_fleche_1_la_ligne_brisee_tient_la_tolerance() {
    let courbes = morceaux(
        &[(0.0, 0.0), (400.0, 300.0), (800.0, -100.0), (900.0, 600.0)],
        true,
    );
    for tolerance in [4.0, 1.0, 0.25] {
        for m in &courbes {
            let brisee = aplatir(std::slice::from_ref(m), tolerance);
            let ecart = ecart_maximal(m, &brisee);
            assert!(
                ecart <= tolerance,
                "tolérance {tolerance} : écart {ecart} sur {} tronçons",
                brisee.len() - 1
            );
        }
    }
}

/// **La formule ne gaspille pas** : pour une tolérance quatre fois plus fine, deux fois plus
/// de tronçons — `n` suit `1/√ε`, pas `1/ε`.
#[test]
fn test_fleche_1_le_nombre_de_troncons_suit_la_racine_de_la_tolerance() {
    let m = morceaux(&[(0.0, 0.0), (300.0, 400.0), (900.0, 0.0)], true)[0];
    let (grossier, fin) = (m.troncons(1.0), m.troncons(0.25));
    assert!(
        fin >= 2 * grossier - 1 && fin <= 2 * grossier + 1,
        "{grossier} puis {fin}"
    );
}

/// **La courbe passe par les points de la flèche**, et elle part et arrive dans l'axe de
/// ses tronçons extrêmes — les reflets de Tauri.
#[test]
fn test_fleche_1_la_courbe_passe_par_ses_points() {
    let points = [(0.0, 0.0), (100.0, 50.0), (200.0, 0.0)];
    let m = morceaux(&points, true);
    assert_eq!(m.len(), 2);
    assert_eq!(m[0].depart(), points[0]);
    assert_eq!(m[0].arrivee(), points[1]);
    assert_eq!(m[1].arrivee(), points[2]);
    let Morceau::Courbe { de, c1, .. } = m[0] else {
        panic!("une courbe");
    };
    // Le reflet de (100, 50) par (0, 0) est (−100, −50) : le premier contrôle regarde
    // (100, 50) − (−100, −50), donc dans l'axe du premier tronçon.
    let (dx, dy) = (c1.0 - de.0, c1.1 - de.1);
    assert!(
        (dx * 50.0 - dy * 100.0).abs() < 1e-9,
        "dans l'axe : ({dx}, {dy})"
    );
}

/// **Deux points font un segment**, courbe demandée ou non — il n'y a rien à courber.
#[test]
fn test_fleche_1_deux_points_font_un_segment() {
    let m = morceaux(&[(0.0, 0.0), (10.0, 0.0)], true);
    assert_eq!(
        m,
        vec![Morceau::Droit {
            de: (0.0, 0.0),
            a: (10.0, 0.0)
        }]
    );
    assert_eq!(m[0].troncons(0.001), 1);
}

/// **Le milieu d'un morceau courbe est sur la courbe** — pas au milieu de sa corde.
#[test]
fn test_fleche_1_le_milieu_d_une_courbe_est_sur_elle() {
    let m = morceaux(&[(0.0, 0.0), (100.0, 100.0), (200.0, 0.0)], true)[0];
    let milieu = m.milieu();
    let corde = (50.0, 50.0);
    assert!(
        (milieu.0 - corde.0).hypot(milieu.1 - corde.1) > 1.0,
        "{milieu:?} ne doit pas être le milieu de la corde"
    );
    assert_eq!(milieu, m.point(0.5));
}

/// **Des points également espacés gardent les nombres de Tauri** : `p₁ + (p₂ − p₀)/6` et
/// `p₂ − (p₃ − p₁)/6`, la spline uniforme — une flèche de ses documents se dessine à l'identique.
#[test]
fn test_fleche_courbe_egale_tauri_a_pas_egaux() {
    let points = [(0.0, 0.0), (300.0, 400.0), (800.0, 400.0), (1100.0, 0.0)];
    let m = morceaux(&points, true);
    let Morceau::Courbe { c1, c2, .. } = m[1] else {
        panic!("une courbe");
    };
    let (p0, p1, p2, p3) = (points[0], points[1], points[2], points[3]);
    let tauri_c1 = (p1.0 + (p2.0 - p0.0) / 6.0, p1.1 + (p2.1 - p0.1) / 6.0);
    let tauri_c2 = (p2.0 - (p3.0 - p1.0) / 6.0, p2.1 - (p3.1 - p1.1) / 6.0);
    for (ici, tauri) in [(c1, tauri_c1), (c2, tauri_c2)] {
        assert!(
            (ici.0 - tauri.0).hypot(ici.1 - tauri.1) < 1e-9,
            "{ici:?} au lieu de {tauri:?}"
        );
    }
}

/// **Une courbe ne remonte pas à travers sa source** (fiche 152) : sa flèche courbe de « URGENT
/// IMPORTANT » (`arrow-g420-2318`, 25/11), ses points tels que le contournement les rend — la
/// sortie sous la carte, le coin du nœud du dessous 38 unités plus loin, puis 1 950 d'un coup.
/// La spline uniforme y faisait une boucle qui montait jusqu'à sa troisième ligne.
#[test]
fn test_fleche_courbe_ne_boucle_pas_dans_sa_source() {
    let (gauche, haut, droite, bas) = (-1577.17, -1446.47, -1126.15, -1257.67);
    let points = [
        (-1555.18, -1252.39),
        (-1589.17, -1235.74),
        (-2602.03, 425.57),
        (-2629.41, 3238.52),
    ];
    for m in morceaux(&points, true) {
        for k in 0..=1000 {
            let (x, y) = m.point(f64::from(k) / 1000.0);
            let dedans = gauche < x && x < droite && haut < y && y < bas;
            assert!(!dedans, "({x:.1}, {y:.1}) est dans sa source");
        }
    }
}

/// **Deux points confondus ne cassent rien** : un tronçon nul ne compte pour rien (sa limite),
/// jamais un `NaN` qui effacerait la flèche.
#[test]
fn test_fleche_courbe_un_point_double_reste_fini() {
    let points = [(0.0, 0.0), (100.0, 50.0), (100.0, 50.0), (200.0, 0.0)];
    for m in morceaux(&points, true) {
        let Morceau::Courbe { de, c1, c2, a } = m else {
            panic!("une courbe");
        };
        for p in [de, c1, c2, a] {
            assert!(p.0.is_finite() && p.1.is_finite(), "{m:?}");
        }
    }
}

/// `f`, sur son fil, qui doit finir en vingt secondes : un gel tombe au lieu de geler la suite.
fn sans_gel<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    let (envoi, fin) = std::sync::mpsc::channel();
    let fil = std::thread::spawn(move || {
        let _ = envoi.send(f());
    });
    match fin.recv_timeout(std::time::Duration::from_secs(20)) {
        Ok(v) => v,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("ne finit pas : un gel"),
        Err(_) => std::panic::resume_unwind(fil.join().expect_err("le fil est tombé")),
    }
}

/// Un V courbe qui passe par l'origine, ses branches à `l` du centre.
fn v_courbe(l: f64) -> Vec<Morceau> {
    morceaux(&[(-l, -l), (0.0, 0.0), (l, -l)], true)
}

/// Un cadre carré de demi-côté `r` autour de `c`.
fn autour(c: Point, r: f64) -> Cadre {
    [c.0 - r, c.1 - r, c.0 + r, c.1 + r]
}

/// **🐞 177 — une courbe vue en entier se trace comme avant, point pour point** : rien ne se
/// coupe quand elle n'est pas plus grande que l'écran.
#[test]
fn test_177_une_courbe_vue_en_entier_se_trace_comme_avant() {
    let courbe = v_courbe(300.0);
    for tolerance in [1.0, 0.25, 0.001] {
        let avant = aplatir(&courbe, tolerance);
        let dans = aplatir_dans(&courbe, tolerance, autour((0.0, 0.0), 400.0), 800.0);
        assert_eq!(dans, avant, "tolérance {tolerance}");
    }
}

/// **🐞 177 — le compte de points ne dépend que de l'écran** : de 10³ à 10³⁰⁰, le V vu de près
/// à travers un écran de 1 000 unités, au quart d'unité, tient sous le même compte ; et dans le
/// cadre, la ligne brisée suit la courbe à la tolérance près. Avant, à 10¹⁵, des centaines de
/// millions de points.
#[test]
fn test_177_le_compte_de_points_ne_depend_que_de_l_ecran() {
    let (tolerance, ecran) = (0.25, 1000.0);
    let cadre = autour((0.0, 0.0), ecran / 2.0);
    let mut comptes = Vec::new();
    for l in [1e3, 1e6, 1e9, 1e15, 1e100, 1e300] {
        let courbe = v_courbe(l);
        let copie = courbe.clone();
        let brisee = sans_gel(move || aplatir_dans(&copie, tolerance, cadre, ecran));
        comptes.push(brisee.len());
        // Dans le cadre, la courbe ne s'écarte nulle part de la ligne brisée.
        for m in &courbe {
            for k in 0..=20_000 {
                let p = m.point(f64::from(k) / 20_000.0);
                if touche([p.0, p.1, p.0, p.1], cadre) {
                    let d = brisee
                        .windows(2)
                        .map(|s| crate::geometry::distance_to_segment(p, s[0], s[1]))
                        .fold(f64::INFINITY, f64::min);
                    assert!(d <= tolerance * 1.001, "à {l} : écart {d} en {p:?}");
                }
            }
        }
    }
    // Ce qu'un écran demande, au plus : la formule de Wang pour une courbe de sa taille, par
    // morceau vu (deux), et un point par coupe (la descente, de la taille du monde à l'écran).
    let wang = (4.25_f64 * ecran / tolerance).sqrt().ceil() as usize;
    for (n, l) in comptes.iter().zip([1e3_f64, 1e6, 1e9, 1e15, 1e100, 1e300]) {
        let coupes = 2 * 2 * (l / ecran).log2().max(0.0).ceil() as usize;
        assert!(
            *n <= 2 * wang + coupes + 1,
            "à {l} : {n} points ({comptes:?})"
        );
    }
}

/// **🐞 177 — le clic vise la ligne brisée que le dessin trace** : coupée au même écran, la
/// courbe a, dans la bande du pointeur, les mêmes segments pour le clic que pour le dessin.
#[test]
fn test_177_le_clic_et_le_dessin_coupent_aux_memes_endroits() {
    let (tolerance, ecran) = (0.25, 1000.0);
    // Dix fois l'écran : elle se coupe, et reste courbe à l'écran.
    let courbe = v_courbe(1e4);
    let cadre = autour((0.0, 0.0), ecran / 2.0);
    let dessin = aplatir_dans(&courbe, tolerance, cadre, ecran);
    assert_ne!(
        dessin,
        aplatir(&courbe, tolerance),
        "aveugle : rien ne s'est coupé"
    );
    let traces: Vec<&[Point]> = dessin.windows(2).collect();
    let vus: Vec<Point> = dessin
        .iter()
        .copied()
        .filter(|p| touche([p.0, p.1, p.0, p.1], cadre))
        .collect();
    let mut vises = 0;
    for pointeur in vus.iter().step_by(3) {
        let bande = autour(*pointeur, 12.0);
        let clic = aplatir_dans(&courbe, tolerance, bande, ecran);
        for s in clic.windows(2) {
            let ([ax, ay], [bx, by]) = ([s[0].0, s[0].1], [s[1].0, s[1].1]);
            if touche([ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)], bande) {
                assert!(traces.contains(&s), "{s:?} visé, pas tracé");
                vises += 1;
            }
        }
    }
    assert!(
        vises > 3,
        "l'épreuve serait aveugle : {vises} segments dans les bandes"
    );
}

/// **🐞 177 — une courbe que le calcul ne sépare plus ne fait pas tourner la descente** :
/// infinie, `NaN`, ou vue à 10³⁰⁰ de l'origine — là, deux nombres voisins du calcul sont à 10²⁸⁴
/// l'un de l'autre, bien plus que l'écran : ses moitiés cessent de rétrécir, et elle se trace par
/// sa corde, qu'aucune ligne brisée ne battrait.
#[test]
fn test_177_une_courbe_que_le_calcul_ne_separe_plus() {
    let loin = 1e300;
    let cas = [
        (
            morceaux(
                &[(-f64::INFINITY, 0.0), (0.0, 0.0), (f64::INFINITY, 0.0)],
                true,
            ),
            (0.0, 0.0),
        ),
        (
            morceaux(&[(-f64::NAN, 0.0), (0.0, 0.0), (f64::NAN, 1.0)], true),
            (0.0, 0.0),
        ),
        (
            morceaux(&[(-f64::MAX, 0.0), (0.0, 0.0), (f64::MAX, -f64::MAX)], true),
            (0.0, 0.0),
        ),
        (
            morceaux(
                &[
                    (loin - 1e301, loin - 1e301),
                    (loin, loin),
                    (loin + 1e301, loin - 1e301),
                ],
                true,
            ),
            (loin, loin),
        ),
    ];
    for (courbe, centre) in cas {
        let brisee = sans_gel(move || aplatir_dans(&courbe, 0.25, autour(centre, 500.0), 1000.0));
        assert!(
            brisee.len() < 10_000,
            "en {centre:?} : {} points",
            brisee.len()
        );
    }
}

/// **🐞 177 — viser une courbe de 10¹⁵ ne regarde que la bande du pointeur** : le clic finit, et
/// trouve la courbe qui passe sous lui.
#[test]
fn test_177_viser_une_courbe_demesuree_finit() {
    use crate::types::{Annotation, Point2D};
    let l = 1e15;
    let mut fleche = Annotation::arrow("v", -l, -l, l, -l);
    if let Annotation::Arrow {
        arrow_type,
        waypoints,
        ..
    } = &mut fleche
    {
        *arrow_type = Some("curved".to_string());
        waypoints.push(Point2D { x: 0.0, y: 0.0 });
    }
    let visee = sans_gel(move || {
        let libre = |_: &str| None;
        crate::arrow::at(
            std::slice::from_ref(&fleche),
            libre,
            (0.0, 1.0),
            (
                1.0,
                Some(crate::arrow::Regard {
                    pixels: 1440.0,
                    echelle: 1.0,
                }),
            ),
        )
        .map(|(_, d)| d)
    });
    assert!(visee.is_some_and(|d| d <= 1.0), "{visee:?}");
}

/// **🐞 177 — une part que le calcul ne sépare plus devient sa corde**, sans descendre : à 10³⁰⁰,
/// entre deux nombres voisins du calcul, ses moitiés ne rétrécissent pas.
#[test]
fn test_177_une_part_que_le_calcul_ne_separe_plus_devient_sa_corde() {
    let x = 1e300_f64;
    let voisin = f64::from_bits(x.to_bits() + 1);
    let part = Morceau::Courbe {
        de: (x, x),
        c1: (voisin, x),
        c2: (x, voisin),
        a: (voisin, voisin),
    };
    assert!(
        taille(part.enveloppe()) > 1000.0,
        "aveugle : la part doit dépasser l'écran"
    );
    let decoupe = part.decoupe(autour((x, x), 500.0), 1000.0, None);
    assert!(matches!(decoupe, Decoupe::Corde), "elle se coupe encore");
}

/// **🐞 183 — la loi du trait plein, exactement** (fiche 419) : une part couvre ce qu'on voit
/// quand la **diagonale** de son enveloppe réunie au vu est sous le rayon — pas son plus grand
/// côté. Une enveloppe de 3 × 4 sur un vu ponctuel : diagonale 5.
#[test]
fn bug_183_une_part_couvre_le_vu_sous_sa_diagonale() {
    let (e, vu) = ([0.0, 0.0, 3.0, 4.0], [0.0, 0.0, 0.0, 0.0]);
    assert!(!couvre(e, vu, 5.0), "à 5, la diagonale n'est pas dessous");
    assert!(couvre(e, vu, 5.001));
    assert!(
        !couvre(e, [10.0, 0.0, 10.0, 0.0], 5.001),
        "le vu compte dans la réunion"
    );
}
