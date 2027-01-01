//! Les épreuves de la loi, et de son instrument processeur.
//!
//! La loi se vérifie contre une **construction indépendante** : le bord échantillonné point par
//! point, ses distances et ses abscisses mesurées à la force brute. L'instrument se vérifie
//! contre la loi elle-même, évaluée en **chaque** pixel : le découpage en segments ne doit rien
//! changer, au bit près.

use super::*;
use crate::report::Pixel;
use std::f64::consts::PI;

/// Le bord d'un rectangle arrondi, échantillonné dans l'ordre du parcours : `(x, y, s)`, en
/// `f64`, construit sans rien emprunter au module.
fn bord_echantillonne(f: &Arrondi, pas: f64) -> Vec<(f64, f64, f64)> {
    let (g, h, d, b, r) = (
        f64::from(f.gauche),
        f64::from(f.haut),
        f64::from(f.droite),
        f64::from(f.bas),
        f64::from(f.rayon),
    );
    let mut points = Vec::new();
    let mut s = 0.0;
    let droit = |x0: f64, y0: f64, x1: f64, y1: f64, s: &mut f64, pts: &mut Vec<_>| {
        let l = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
        let n = (l / pas).ceil().max(1.0) as usize;
        for i in 0..n {
            let t = i as f64 / n as f64;
            pts.push((x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, *s + l * t));
        }
        *s += l;
    };
    let arc = |cx: f64, cy: f64, a0: f64, s: &mut f64, pts: &mut Vec<_>| {
        let l = r * PI / 2.0;
        let n = (l / pas).ceil().max(1.0) as usize;
        for i in 0..n {
            let t = i as f64 / n as f64;
            let a = a0 + t * PI / 2.0;
            pts.push((cx + r * a.cos(), cy + r * a.sin(), *s + l * t));
        }
        *s += l;
    };
    droit(g + r, h, d - r, h, &mut s, &mut points);
    arc(d - r, h + r, -PI / 2.0, &mut s, &mut points);
    droit(d, h + r, d, b - r, &mut s, &mut points);
    arc(d - r, b - r, 0.0, &mut s, &mut points);
    droit(d - r, b, g + r, b, &mut s, &mut points);
    arc(g + r, b - r, PI / 2.0, &mut s, &mut points);
    droit(g, b - r, g, h + r, &mut s, &mut points);
    arc(g + r, h + r, PI, &mut s, &mut points);
    points
}

/// Le point du bord le plus proche, à la force brute : sa distance et son abscisse.
fn plus_proche(bord: &[(f64, f64, f64)], x: f64, y: f64) -> (f64, f64) {
    bord.iter()
        .map(|&(bx, by, s)| (((bx - x).powi(2) + (by - y).powi(2)).sqrt(), s))
        .fold((f64::INFINITY, 0.0), |a, b| if b.0 < a.0 { b } else { a })
}

/// Des points pseudo-aléatoires, reproductibles, dans une boîte.
fn points(n: usize, boite: (f32, f32, f32, f32)) -> Vec<(f32, f32)> {
    let mut graine = 0x9e37_79b9_u32;
    let mut suivant = move || {
        graine ^= graine << 13;
        graine ^= graine >> 17;
        graine ^= graine << 5;
        graine as f32 / u32::MAX as f32
    };
    (0..n)
        .map(|_| {
            (
                boite.0 + (boite.2 - boite.0) * suivant(),
                boite.1 + (boite.3 - boite.1) * suivant(),
            )
        })
        .collect()
}

fn forme() -> Arrondi {
    Arrondi::nouveau(40.0, 30.0, 300.0, 180.0, 60.0)
}

/// **La distance est exacte** : celle du point du bord le plus proche, au pas de
/// l'échantillonnage près, avec le signe de l'intérieur.
#[test]
fn test_la_distance_est_celle_du_bord_le_plus_proche() {
    let f = forme();
    let bord = bord_echantillonne(&f, 0.01);
    for (x, y) in points(2_000, (0.0, 0.0, 400.0, 260.0)) {
        let (brute, _) = plus_proche(&bord, f64::from(x), f64::from(y));
        let d = f64::from(f.distance(x, y));
        assert!(
            (d.abs() - brute).abs() < 0.02,
            "en ({x}, {y}) : distance {d}, le bord est a {brute}"
        );
        let dedans = x > f.gauche && x < f.droite && y > f.haut && y < f.bas;
        if d < -0.02 {
            assert!(dedans, "({x}, {y}) se dit dedans et ne l'est pas");
        }
    }
}

/// **Repousser le bord est exact**, y compris rentré au-delà du rayon, où les coins
/// deviennent vifs.
#[test]
fn test_dilater_retire_exactement_la_distance() {
    let f = forme();
    for d in [-80.0_f32, -60.0, -20.0, -0.5, 0.5, 12.0] {
        let g = f.dilate(d);
        for (x, y) in points(500, (0.0, 0.0, 400.0, 260.0)) {
            let attendu = f.distance(x, y) - d;
            // Rentré au-delà du rayon, l'égalité ne vaut que dedans : dehors, la forme rentrée
            // a des coins vifs dont la distance n'est plus celle du bord d'origine.
            if d < -f.rayon && attendu > 0.0 {
                continue;
            }
            let lu = g.distance(x, y);
            assert!(
                (lu - attendu).abs() < 1e-3,
                "dilate({d}) en ({x}, {y}) : {lu} au lieu de {attendu}"
            );
        }
    }
}

/// **L'étendue d'une ligne est l'ensemble où la distance est négative.**
#[test]
fn test_l_etendue_d_une_ligne_est_celle_de_la_distance() {
    let f = forme();
    for i in 0..=260 {
        let y = i as f32 + 0.5;
        match f.etendue(y) {
            None => {
                for x in 0..400 {
                    assert!(f.distance(x as f32, y) > -1e-3, "({x}, {y}) oublie");
                }
            }
            Some((x0, x1)) => {
                assert!(
                    f.distance(x0, y).abs() < 1e-3,
                    "bord gauche de la ligne {y}"
                );
                assert!(f.distance(x1, y).abs() < 1e-3, "bord droit de la ligne {y}");
                assert!(f.distance((x0 + x1) / 2.0, y) <= 1e-3);
            }
        }
    }
}

/// **L'abscisse est celle du point du bord le plus proche**, mesurée le long du parcours.
#[test]
fn test_l_abscisse_est_celle_du_bord_le_plus_proche() {
    let f = forme();
    let bord = bord_echantillonne(&f, 0.01);
    let longueurs = f.longueurs();
    let debuts: Vec<f64> = longueurs
        .iter()
        .scan(0.0, |s, l| {
            let d = *s;
            *s += l;
            Some(d)
        })
        .collect();
    let perimetre: f64 = longueurs.iter().sum();
    for (x, y) in points(2_000, (0.0, 0.0, 400.0, 260.0)) {
        let (_, brute) = plus_proche(&bord, f64::from(x), f64::from(y));
        let (k, local) = f.sur_le_bord(x, y);
        let s = debuts[k] + f64::from(local);
        let ecart = (s - brute).abs().min(perimetre - (s - brute).abs());
        // Au centre, plusieurs points du bord sont à égale distance : l'abscisse n'y est pas
        // définie, et seule compte la distance.
        let d = f64::from(f.distance(x, y));
        let equidistant = d < -f64::from(f.bas - f.haut) / 2.0 + 1.0;
        assert!(
            equidistant || ecart < 0.05,
            "en ({x}, {y}) : abscisse {s}, le bord le plus proche est a {brute}"
        );
    }
}

/// **Le pointillé alterne tiret et vide depuis le départ, et se soude au bout du tour.**
#[test]
fn test_le_pointille_alterne_et_se_soude_au_bout_du_tour() {
    let f = forme();
    let tiret = 10.0;
    let p = f.pointille(tiret);
    let bord = bord_echantillonne(&f, 0.25);
    let perimetre: f64 = f.longueurs().iter().sum();
    for &(x, y, s) in &bord {
        let (k, local) = f.sur_le_bord(x as f32, y as f32);
        let ecart = f64::from(p.ecart(k, local));
        let dans_la_periode = s.rem_euclid(2.0 * f64::from(tiret));
        let loin_des_bouts = (dans_la_periode - f64::from(tiret)).abs() > 0.1
            && dans_la_periode > 0.1
            && dans_la_periode < 2.0 * f64::from(tiret) - 0.1
            && s < perimetre - 2.0 * f64::from(tiret);
        if loin_des_bouts && dans_la_periode < f64::from(tiret) {
            assert_eq!(ecart, 0.0, "s = {s} est sur un tiret");
        } else if loin_des_bouts {
            assert!(ecart > 0.0, "s = {s} est dans un vide");
        }
    }
    // Juste avant la fin du tour, dans un vide : le prochain tiret est le premier.
    let reste_au_bout = perimetre.rem_euclid(2.0 * f64::from(tiret));
    if reste_au_bout > f64::from(tiret) {
        let (k, local) = f.sur_le_bord(f.gauche + f.rayon - 0.01, f.haut);
        let ecart = p.ecart(k, local);
        assert!(
            ecart < 0.1,
            "au bout du tour, le premier tiret est a {ecart}"
        );
    }
}

/// Une membrane d'épreuve : les couches et les opacités de Glucose, à l'échelle `e`.
fn membrane(x: f32, y: f32, l: f32, h: f32, e: f32, selection: bool) -> Membrane {
    let r = 60.0 * e;
    let fond = Arrondi::nouveau(x, y, l, h, r);
    let halo = |pad: f32| {
        Arrondi::nouveau(
            x - pad,
            y - pad,
            l + 2.0 * pad,
            h + 2.0 * pad,
            r + pad / 2.0,
        )
    };
    let tiret = 10.0 * e;
    Membrane {
        remplissages: [
            (halo(20.0 * e), 8.0 / 255.0),
            (halo(10.0 * e), 14.0 / 255.0),
            (fond, 8.0 / 255.0),
        ],
        bord: Bord {
            forme: fond,
            demi_largeur: if selection { 1.0 } else { e },
            pointille: (!selection && tiret >= 1.0).then(|| fond.pointille(tiret)),
            alpha: if selection {
                235.0 / 255.0
            } else {
                115.0 / 255.0
            },
        },
        teinte: [96.0 / 255.0, 165.0 / 255.0, 250.0 / 255.0],
    }
}

/// Une image opaque, sombre, qui n'est pas uniforme : une erreur de composition sur une
/// destination variée ne se cache pas derrière un fond constant.
fn image(l: u32, h: u32) -> Vec<Pixel> {
    (0..l * h)
        .map(|i| {
            let (x, y) = (i % l, i / l);
            [
                (x % 37) as u8 + 11,
                (y % 23) as u8 + 7,
                ((x + y) % 29) as u8 + 13,
                255,
            ]
        })
        .collect()
}

/// La loi écrite à la lettre : chaque couche compte, même absente — le produit des transparences,
/// sans rien sauter. `Membrane::alpha` saute ce qui ne compte pas (fiche 283) ; il doit rendre
/// la même chose au bit près.
fn loi_a_la_lettre(m: &Membrane, x: f32, y: f32) -> f32 {
    let mut transparence = 1.0;
    for (forme, alpha) in &m.remplissages {
        transparence *= 1.0 - alpha * couverture_d_un_plein(forme.distance(x, y));
    }
    transparence *= 1.0 - m.bord.alpha * m.couverture_du_bord(x, y);
    1.0 - transparence
}

/// La référence : la loi évaluée en **chaque** pixel, composée comme l'instrument compose.
fn reference(m: &Membrane, image: &mut [Pixel], l: u32) {
    for (i, pixel) in image.iter_mut().enumerate() {
        let (x, y) = ((i as u32 % l) as f32 + 0.5, (i as u32 / l) as f32 + 0.5);
        let a = loi_a_la_lettre(m, x, y);
        if a > 0.0 {
            peindre::Melange::de(m.teinte, a).poser(pixel);
        }
    }
}

/// **Le découpage en segments ne change rien, au bit près**, sur toutes les formes qui
/// éprouvent ses recoins : entière, débordant de l'image, vue de très près par son coin,
/// sélectionnée, au trait plus fin qu'un pixel, sans halos, sans rayon.
#[test]
fn test_les_segments_rendent_exactement_la_loi_en_chaque_pixel() {
    let (l, h) = (320_u32, 200_u32);
    let mut sans_halos = membrane(30.0, 40.0, 200.0, 120.0, 1.0, false);
    sans_halos.remplissages[0].1 = 0.0;
    sans_halos.remplissages[1].1 = 0.0;
    let cas = [
        ("entiere", membrane(30.5, 25.25, 240.0, 140.0, 1.0, false)),
        (
            "debordante",
            membrane(-80.0, -50.0, 300.0, 400.0, 1.0, false),
        ),
        (
            "par son coin, de pres",
            membrane(90.0, 60.0, 50_000.0, 40_000.0, 40.0, false),
        ),
        (
            "selectionnee",
            membrane(20.0, 20.0, 260.0, 150.0, 0.7, true),
        ),
        ("trait fin", membrane(10.0, 10.0, 250.0, 170.0, 0.2, false)),
        ("sans halos", sans_halos),
        (
            "de tres loin, selectionnee",
            membrane(30.0, 25.0, 300.0, 200.0, 0.02, true),
        ),
        (
            "le papier d'un petit nœud, vu de loin",
            Membrane::plein(
                Arrondi::nouveau(40.37, 30.61, 25.3, 6.2, 4.0),
                [0.1, 0.1, 0.12],
                1.0,
            ),
        ),
        (
            "un bord presque absent",
            Membrane {
                bord: Bord {
                    alpha: 1.0 / 255.0,
                    ..sans_halos.bord
                },
                ..sans_halos
            },
        ),
        ("sans rayon", {
            let mut m = membrane(50.0, 50.0, 150.0, 90.0, 1.0, false);
            m.bord.forme.rayon = 0.0;
            m.remplissages.iter_mut().for_each(|(f, _)| f.rayon = 0.0);
            m
        }),
    ];
    for (nom, m) in cas {
        let mut segments = image(l, h);
        let mut chaque_pixel = segments.clone();
        let encre = peindre(&m, &mut segments, l, h);
        reference(&m, &mut chaque_pixel, l);
        let differents = segments
            .iter()
            .zip(&chaque_pixel)
            .filter(|(a, b)| a != b)
            .count();
        assert_eq!(
            differents, 0,
            "{nom} : {differents} pixels different de la loi"
        );
        assert!(encre, "{nom} : rien n'a ete pose");
        assert_ne!(segments, image(l, h), "{nom} : l'image n'a pas change");
    }
}

/// **Loin du coin d'une très grande membrane, le bord reste net en `f32`** : sa place est
/// juste au centième de pixel près, là où un calcul depuis le centre tremblerait d'un quart.
#[test]
fn test_le_bord_d_une_membrane_immense_reste_a_sa_place() {
    let f = Arrondi::nouveau(100.25, 80.75, 3.0e6, 2.0e6, 60.0 * 400.0);
    // Sur le bord gauche, loin des coins : la distance est l'écart horizontal, exactement.
    for dx in [-3.0_f32, -0.5, 0.0, 0.25, 2.0] {
        let d = f.distance(100.25 + dx, 80.75 + 30_000.0);
        assert!((d + dx).abs() < 0.01, "a {dx} du bord : {d}");
    }
}

/// **Une membrane dont un bord est à l'infini se peint sans paniquer** (fiche 406) : le fuzz du
/// dessin l'a trouvée, une membrane de 10³⁸ (ce que le décodeur et les IA admettent) projetée à
/// l'écran. Son bord droit à `+∞` faisait déborder la fin de la ligne. Elle couvre l'image.
#[test]
fn test_une_membrane_au_bord_infini_se_peint() {
    for (x, l) in [
        (10.0, f32::INFINITY),
        (f32::NEG_INFINITY, f32::INFINITY),
        (10.0, 1.0e38),
    ] {
        let m = membrane(x, 10.0, l, 30.0, 1.0, false);
        let mut img = image(64, 48);
        assert!(
            peindre(&m, &mut img, 64, 48),
            "x = {x}, largeur = {l} : rien de peint"
        );
    }
}

/// **Les couvertures sont celles du filtre-boîte** : entière, nulle, et la moitié au bord.
#[test]
fn test_les_couvertures_sont_celles_du_filtre_boite() {
    assert_eq!(couverture_d_un_plein(-3.0), 1.0);
    assert_eq!(couverture_d_un_plein(3.0), 0.0);
    assert_eq!(couverture_d_un_plein(0.0), 0.5);
    assert_eq!(couverture_d_un_trait(0.0, 2.0), 1.0);
    assert_eq!(couverture_d_un_trait(2.0, 2.0), 0.5);
    assert_eq!(couverture_d_un_trait(3.0, 2.0), 0.0);
    // Un trait d'un quart de pixel ne couvre jamais qu'un quart du pixel.
    assert!((couverture_d_un_trait(0.0, 0.125) - 0.25).abs() < 1e-6);
}

/// **La couverture d'un trait est paire, au bit près** : une distance signée s'y passe telle
/// quelle — le nuanceur des formes la lit ainsi, des deux côtés d'un liseré (fiche 73).
#[test]
fn test_la_couverture_d_un_trait_est_paire_au_bit_pres() {
    let mut essais = 0;
    for h in [0.1f32, 0.375, 0.75, 3.0, 4.5, 1000.25] {
        for k in -4000..=4000 {
            let d = k as f32 * 0.003_7;
            let (a, b) = (couverture_d_un_trait(d, h), couverture_d_un_trait(-d, h));
            assert_eq!(a.to_bits(), b.to_bits(), "d = {d}, h = {h} : {a} et {b}");
            essais += usize::from(a > 0.0 && a < 1.0);
        }
    }
    assert!(essais > 1000, "l'épreuve doit exercer les bords ({essais})");
}

/// **Une image qui ment sur sa taille, ou une membrane hors de l'image, ne dessine rien.**
#[test]
fn test_rien_ne_se_pose_hors_de_l_image_ni_sur_une_taille_fausse() {
    let m = membrane(10.0, 10.0, 100.0, 60.0, 1.0, false);
    let mut img = image(64, 48);
    assert!(!peindre(&m, &mut img, 64, 47));
    let loin = membrane(1_000.0, 1_000.0, 100.0, 60.0, 1.0, false);
    assert!(!peindre(&loin, &mut img, 64, 48));
    assert_eq!(img, image(64, 48));
}

// ── Le rectangle droit, à la couverture exacte (fiche 97) ──────────────────────────────────

/// L'encre posée par un rectangle blanc d'opacité 1 sur une image vide : la somme du canal
/// d'opacité, sur 255, et le nombre de pixels touchés.
fn encre_d_un_rectangle(boite: (f32, f32, f32, f32)) -> (f32, usize) {
    let (l, h) = (40u32, 20u32);
    let mut image: Vec<Pixel> = vec![[0, 0, 0, 0]; (l * h) as usize];
    peindre_un_rectangle(boite, ([1.0, 1.0, 1.0], 1.0), &mut image, (l, h));
    let touches = image.iter().filter(|p| p[3] > 0).count();
    (
        image.iter().map(|p| f32::from(p[3])).sum::<f32>() / 255.0,
        touches,
    )
}

/// **Sur la grille, le rectangle est net** : ses pixels pleins, rien autour.
#[test]
fn rectangle_sur_la_grille_des_pixels() {
    let (encre, touches) = encre_d_un_rectangle((3.0, 2.0, 13.0, 7.0));
    assert_eq!(touches, 50);
    assert_eq!(encre, 50.0);
}

/// **L'encre posée est l'aire du rectangle**, à toute place et à toute épaisseur — à moins d'un
/// demi-niveau par pixel touché, ce que l'arrondi d'un octet garantit. La loi des membranes ne
/// le tenait pas sous le pixel : un filet d'un dixième y prenait jusqu'à cinq dixièmes.
#[test]
fn rectangle_l_encre_est_l_aire_a_toute_epaisseur() {
    let mut graine = 7u64;
    let mut tirer = |borne: f32| {
        graine = graine
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (graine >> 40) as f32 / (1u64 << 24) as f32 * borne
    };
    for _ in 0..300 {
        let (x, y) = (1.0 + tirer(20.0), 1.0 + tirer(10.0));
        let (w, hh) = (0.05 + tirer(15.0), 0.05 + tirer(6.0));
        let (encre, touches) = encre_d_un_rectangle((x, y, x + w, y + hh));
        assert!(
            (encre - w * hh).abs() <= touches as f32 * 0.5 / 255.0 + 1e-4,
            "({x}, {y}) {w} × {hh} : encre {encre}, aire {}",
            w * hh
        );
    }
    // Un filet d'un dixième de pixel, centré sur une rangée de pixels : un dixième, pas plus.
    let (filet, _) = encre_d_un_rectangle((5.0, 9.45, 25.0, 9.55));
    assert!(
        (filet - 2.0).abs() < 0.05,
        "le filet d'un dixième garde 2,0 : {filet}"
    );
    let loi = Membrane::plein(Arrondi::nouveau(5.0, 9.45, 20.0, 0.1, 0.0), [1.0; 3], 1.0);
    let mut image: Vec<Pixel> = vec![[0, 0, 0, 0]; 800];
    peindre(&loi, &mut image, 40, 20);
    let par_la_loi: f32 = image.iter().map(|p| f32::from(p[3])).sum::<f32>() / 255.0;
    assert!(
        par_la_loi > 5.0,
        "la preuve à l'envers : la loi des membranes y prenait {par_la_loi}"
    );
}

/// **Une boîte vide ou non finie ne dessine rien.**
#[test]
fn rectangle_vide_ou_non_fini() {
    for boite in [
        (5.0, 5.0, 5.0, 9.0),
        (5.0, 5.0, 2.0, 9.0),
        (f32::NAN, 1.0, 9.0, 9.0),
        (1.0, 1.0, f32::INFINITY, 9.0),
    ] {
        assert_eq!(encre_d_un_rectangle(boite), (0.0, 0), "{boite:?}");
    }
}

/// **Le papier de deux mille nœuds vus de loin** (fiche 283) : des pleins de 25 × 6 pixels aux
/// coins de 3, posés à des abscisses non entières sur un écran de 2560 × 1440 — le zoom arrière
/// au pilote, où ce papier prenait 18 % du processeur. Un repère, pas une preuve.
#[test]
#[ignore = "mesure un temps : sensible à la charge de la machine"]
fn banc_le_papier_de_deux_mille_petits_noeuds() {
    let (l, h) = (2560_u32, 1440_u32);
    let pleins: Vec<Membrane> = (0..2000)
        .map(|i| {
            let (x, y) = ((i % 80) as f32 * 31.7 + 0.37, (i / 80) as f32 * 55.3 + 0.61);
            Membrane::plein(
                Arrondi::nouveau(x, y, 25.3, 6.2, 4.0),
                [0.1, 0.1, 0.12],
                1.0,
            )
        })
        .collect();
    let mut ecran = image(l, h);
    // Le meilleur de cinq séries : le plus proche de ce que coûte le calcul, hors de la charge.
    const TOURS: u32 = 20;
    let par_tour = (0..5)
        .map(|_| {
            let debut = std::time::Instant::now();
            for _ in 0..TOURS {
                for m in &pleins {
                    peindre(m, &mut ecran, l, h);
                }
            }
            debut.elapsed() / TOURS
        })
        .min()
        .unwrap_or_default();
    println!(
        "  papier de 2 000 petits nœuds : {:.3} ms, {:.0} ns par nœud",
        par_tour.as_secs_f64() * 1e3,
        par_tour.as_secs_f64() * 1e9 / 2000.0
    );
}

/// **Le pointillé d'un contour se referme** : autant de tirets que de vides, le dernier vide aussi long que les autres, et un tiret
/// à moins d'un demi-motif de celui qu'on demandait (CONTOUR-1).
#[test]
fn contour_709_le_pointille_ferme_n_a_pas_de_couture() {
    for (largeur, hauteur, rayon) in [(300.0, 180.0, 60.0), (241.0, 87.0, 0.0), (63.0, 53.0, 26.0)]
    {
        let f = Arrondi::nouveau(40.0, 30.0, largeur, hauteur, rayon);
        let p = f.pointille_ferme(7.0);
        let perimetre: f64 = f.longueurs().iter().sum();
        let motifs = perimetre / (2.0 * f64::from(p.tiret));
        assert!((motifs - motifs.round()).abs() < 1e-3, "{motifs} motifs");
        assert!((p.tiret - 7.0).abs() < 1.0, "{}", p.tiret);
        // Au bout du tour, juste avant le premier tiret : au bord d'un vide, pas au milieu d'un tiret soudé.
        let fin = 0.25 * p.tiret;
        let restes = [p.restes[7] - fin, p.restes[6] - fin];
        let morceau = if rayon > 0.0 { 7 } else { 6 };
        let ecart = p.ecart(morceau, restes[7 - morceau]);
        assert!((ecart - fin).abs() < 1e-2, "{ecart} pour {fin}");
    }
}
