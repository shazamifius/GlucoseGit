//! Le report comparé à un échantillonneur naïf, en virgule flottante : ce que l'arithmétique
//! fixe de `reporter_en_echantillonnant` doit retrouver, pixel par pixel, à un octet près.

use super::*;

fn source(largeur: u32, hauteur: u32) -> Vec<Pixel> {
    (0..largeur * hauteur)
        .map(|i| {
            let (x, y) = (i % largeur, i / largeur);
            [
                (x * 53 + y * 7) as u8,
                (y * 61 + x * 3) as u8,
                ((x * 29) ^ (y * 41)) as u8,
                255,
            ]
        })
        .collect()
}

/// Le pixel que donnerait un échantillonneur naïf au centre `(cx, cy)` de la destination.
fn attendu(src: &[Pixel], l: u32, h: u32, pose: Pose, c: (f64, f64), filtre: Filtre) -> [f64; 3] {
    let u = (c.0 - f64::from(pose.x)) / f64::from(pose.largeur) * f64::from(l);
    let v = (c.1 - f64::from(pose.y)) / f64::from(pose.hauteur) * f64::from(h);
    let texel = |x: i64, y: i64| {
        let p = src
            [(y.clamp(0, i64::from(h) - 1) * i64::from(l) + x.clamp(0, i64::from(l) - 1)) as usize];
        [f64::from(p[0]), f64::from(p[1]), f64::from(p[2])]
    };
    match filtre {
        Filtre::PlusProche => texel(u.floor() as i64, v.floor() as i64),
        Filtre::Lisse => {
            let (tx, ty) = (u - 0.5, v - 0.5);
            let (x0, y0) = (tx.floor(), ty.floor());
            let (fx, fy) = (tx - x0, ty - y0);
            let (x0, y0) = (x0 as i64, y0 as i64);
            let mut out = [0.0; 3];
            for (k, o) in out.iter_mut().enumerate() {
                let haut = texel(x0, y0)[k] * (1.0 - fx) + texel(x0 + 1, y0)[k] * fx;
                let bas = texel(x0, y0 + 1)[k] * (1.0 - fx) + texel(x0 + 1, y0 + 1)[k] * fx;
                *o = haut * (1.0 - fy) + bas * fy;
            }
            out
        }
    }
}

fn verifier(pose: Pose, filtre: Filtre, tolerance: f64) {
    let (l, h) = (4u32, 3u32);
    let src = source(l, h);
    let vue = Vue::nouvelle(&src, l, h).unwrap();
    let mut fond = vec![[9u8, 9, 9, 255]; 32 * 32];
    let mut dest = VueMut::nouvelle(&mut fond, 32, 32).unwrap();
    let clip = Boite::nouvelle(0.0, 0.0, 32.0, 32.0);
    let ecrits = reporter(&mut dest, &vue, pose, clip, Melange::Remplacer, filtre);
    let mut vus = 0;
    for py in 0..32u32 {
        for px in 0..32u32 {
            let c = (f64::from(px) + 0.5, f64::from(py) + 0.5);
            let dedans = c.0 >= f64::from(pose.x)
                && c.0 < f64::from(pose.x + pose.largeur)
                && c.1 >= f64::from(pose.y)
                && c.1 < f64::from(pose.y + pose.hauteur);
            let p = fond[(py * 32 + px) as usize];
            if !dedans {
                assert_eq!(p, [9, 9, 9, 255], "({px}, {py}) hors pose a été écrit");
                continue;
            }
            vus += 1;
            let a = attendu(&src, l, h, pose, c, filtre);
            for k in 0..3 {
                assert!(
                    (f64::from(p[k]) - a[k]).abs() <= tolerance,
                    "{pose:?} {filtre:?} ({px}, {py}) canal {k} : {} contre {}",
                    p[k],
                    a[k]
                );
            }
        }
    }
    assert_eq!(ecrits, vus, "le nombre de pixels écrits");
}

#[test]
fn le_plus_proche_prend_le_texel_sous_le_centre_du_pixel() {
    for (x, y, l, h) in [
        (0.25, 0.75, 8.0, 6.0),
        (3.25, 2.75, 16.0, 12.0),
        (1.25, 1.5, 4.0, 3.0),
    ] {
        verifier(
            Pose {
                x,
                y,
                largeur: l,
                hauteur: h,
            },
            Filtre::PlusProche,
            0.0,
        );
    }
}

#[test]
fn le_lisse_interpole_comme_un_echantillonneur_naif() {
    for (x, y, l, h) in [
        (0.25, 0.75, 8.0, 6.0),
        (1.5, 2.0, 5.0, 7.0),
        (3.3, 2.1, 9.7, 8.2),
        (2.0, 5.5, 20.0, 15.0),
    ] {
        verifier(
            Pose {
                x,
                y,
                largeur: l,
                hauteur: h,
            },
            Filtre::Lisse,
            2.0,
        );
    }
}

#[test]
fn une_vue_n_existe_que_pour_une_image_non_vide_de_la_bonne_taille() {
    let un = [[1u8, 2, 3, 255]];
    assert!(Vue::nouvelle(&un, 1, 1).is_some());
    assert!(Vue::nouvelle(&[], 0, 1).is_none());
    assert!(Vue::nouvelle(&[], 1, 0).is_none());
    assert!(Vue::nouvelle(&un, 1, 2).is_none());
    let mut un = [[1u8, 2, 3, 255]];
    assert!(VueMut::nouvelle(&mut un, 1, 1).is_some());
    assert!(VueMut::nouvelle(&mut [], 0, 1).is_none());
    assert!(VueMut::nouvelle(&mut [], 1, 0).is_none());
    assert!(VueMut::nouvelle(&mut un, 2, 1).is_none());
}

#[test]
fn une_fenetre_n_est_retenue_que_dans_l_image_et_sans_croisement() {
    let px = vec![[0u8; 4]; 16];
    let fenetre = |f: [u32; 4]| Vue::nouvelle(&px, 4, 4).unwrap().avec_fenetre(f).fenetre;
    let toute = [0, 0, 3, 3];
    assert_eq!(fenetre([1, 1, 2, 2]), [1, 1, 2, 2]);
    assert_eq!(fenetre([2, 0, 2, 3]), [2, 0, 2, 3], "une colonne");
    assert_eq!(fenetre([0, 1, 3, 1]), [0, 1, 3, 1], "une ligne");
    assert_eq!(fenetre([0, 0, 4, 3]), toute, "droite hors de l'image");
    assert_eq!(fenetre([0, 0, 3, 4]), toute, "bas hors de l'image");
    assert_eq!(fenetre([3, 0, 2, 3]), toute, "bords croisés en x");
    assert_eq!(fenetre([0, 3, 3, 2]), toute, "bords croisés en y");
}

#[test]
fn le_domaine_est_vide_pour_une_pose_ou_un_clip_vide_et_se_borne_a_la_destination() {
    let mut fond = vec![[0u8; 4]; 8 * 6];
    let dest = VueMut::nouvelle(&mut fond, 8, 6).unwrap();
    let grand = Boite::nouvelle(-50.0, -50.0, 500.0, 500.0);
    let pose = |x, y, l, h| Pose {
        x,
        y,
        largeur: l,
        hauteur: h,
    };
    assert_eq!(
        domaine(&dest, pose(-5.0, -5.0, 100.0, 100.0), grand),
        Some((0, 0, 7, 5))
    );
    assert_eq!(domaine(&dest, pose(0.0, 0.0, 0.0, 4.0), grand), None);
    assert_eq!(domaine(&dest, pose(0.0, 0.0, 4.0, 0.0), grand), None);
    assert_eq!(
        domaine(
            &dest,
            pose(0.0, 0.0, 4.0, 4.0),
            Boite::nouvelle(0.0, 0.0, 0.0, 5.0)
        ),
        None
    );
    assert_eq!(
        domaine(
            &dest,
            pose(0.0, 0.0, 4.0, 4.0),
            Boite::nouvelle(0.0, 0.0, 5.0, 0.0)
        ),
        None
    );
    assert_eq!(
        domaine(&dest, pose(0.0, 0.0, 4.0, 4.0), grand),
        Some((0, 0, 3, 3))
    );
}
