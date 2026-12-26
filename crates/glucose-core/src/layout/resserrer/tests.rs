//! ORDRE-1 : au hasard, puis chaque promesse à part.

use super::*;
use crate::hasard::Hasard;

fn bloc(x: f64, y: f64, l: f64, h: f64) -> ASerrer {
    ASerrer {
        avant: Rect::new(x, y, l, h),
        taille: (l, h),
        air: 32.0,
    }
}

/// Les blocs à leur nouvelle place.
fn poses(blocs: &[ASerrer]) -> Vec<ASerrer> {
    (blocs.iter().zip(resserrer(blocs)))
        .map(|(b, (x, y))| ASerrer {
            avant: Rect::new(x, y, b.taille.0, b.taille.1),
            ..*b
        })
        .collect()
}

fn niveau(blocs: &[ASerrer]) -> Niveau {
    Niveau {
        boites: (blocs.iter())
            .map(|b| [b.avant.left, b.avant.top, b.avant.width, b.avant.height])
            .collect(),
        airs: blocs.iter().map(|b| b.air).collect(),
    }
}

fn au_hasard(graine: u64) -> Vec<ASerrer> {
    let mut h = Hasard::de(graine);
    let mut entre = |a: u64, b: u64| (a + h.suivant() % (b - a)) as f64;
    let n = entre(2, 40) as usize;
    let etendue = 900 * (n as f64).sqrt() as u64 + 1;
    (0..n)
        .map(|_| {
            let (l, haut) = (entre(1, 5) * 300.0, entre(50, 2500));
            let garde = entre(0, 3) > 0.0;
            ASerrer {
                avant: Rect::new(entre(0, etendue), entre(0, etendue), l, haut),
                taille: if garde {
                    (l, haut)
                } else {
                    (600.0, haut * 1.5)
                },
                air: entre(1, 8) * 32.0,
            }
        })
        .collect()
}

/// **Rien ne se recouvre, et une seconde fois rien ne bouge**, quelles que soient les boîtes d'avant.
#[test]
fn ordre_1_au_hasard_propre_et_stable() {
    for graine in 0..400 {
        let apres = poses(&au_hasard(graine));
        assert!(niveau(&apres).propre(), "graine {graine} : ça se recouvre");
        let encore = poses(&apres);
        for (a, b) in apres.iter().zip(&encore) {
            let bouge = (a.avant.left - b.avant.left).abs() + (a.avant.top - b.avant.top).abs();
            assert!(bouge < RIEN, "graine {graine} : bouge encore de {bouge}");
        }
    }
}

/// Deux blocs gardent leur côté, et le vide entre eux se ferme jusqu'à leur air.
#[test]
fn ordre_1_le_vide_se_ferme_et_l_ordre_reste() {
    let v = poses(&[
        bloc(9000.0, 40.0, 600.0, 300.0),
        bloc(0.0, 0.0, 600.0, 300.0),
        bloc(20.0, 5000.0, 600.0, 300.0),
    ]);
    assert_eq!((v[1].avant.left, v[1].avant.top), (0.0, 0.0));
    assert_eq!(
        (v[0].avant.left, v[0].avant.top),
        (632.0, 0.0),
        "à droite, aligné en haut"
    );
    assert_eq!((v[2].avant.left, v[2].avant.top), (0.0, 332.0), "dessous");
}

/// L'écart entre deux blocs est l'air du plus exigeant des deux.
#[test]
fn ordre_1_le_plus_grand_air_l_emporte() {
    let mut grand = bloc(5000.0, 0.0, 600.0, 300.0);
    grand.air = 500.0;
    let v = poses(&[bloc(0.0, 0.0, 600.0, 300.0), grand]);
    assert_eq!(v[1].avant.left, 1100.0);
}

/// **Un niveau rangé où un bloc grandit** : ce qui est dessous descend, le reste ne bouge pas.
#[test]
fn ordre_1_un_bloc_qui_grandit_n_ecarte_que_ce_qu_il_recouvre() {
    let mut blocs = [
        bloc(100.0, 50.0, 600.0, 300.0),
        bloc(100.0, 382.0, 600.0, 300.0),
        bloc(732.0, 50.0, 600.0, 632.0),
    ];
    blocs[0].taille.1 = 400.0;
    let v = resserrer(&blocs);
    assert_eq!(v, [(100.0, 50.0), (100.0, 482.0), (732.0, 50.0)]);
}

/// **On ne dérange pas pour rien** : un petit vide laissé par la main reste ; un grand se ferme.
#[test]
fn ordre_1_un_petit_vide_reste() {
    let deux = |ecart: f64| {
        let blocs = [
            bloc(0.0, 0.0, 600.0, 300.0),
            bloc(600.0 + ecart, 0.0, 600.0, 300.0),
        ];
        resserrer(&blocs)[1].0
    };
    assert_eq!(deux(100.0), 700.0);
    assert_eq!(deux(1000.0), 632.0);
}

/// Rien, un seul bloc, deux blocs au même endroit : aucune panique, et rien de superposé.
/// **En hauteur, il s'aligne sur un bloc déjà posé** plutôt que d'aller au bord de la place qu'il a.
#[test]
fn ordre_593_en_hauteur_il_s_aligne_sur_un_voisin() {
    // En bas à droite d'un grand bloc, au ras de son pied : il pourrait y rester.
    let places = resserrer(&[
        bloc(0.0, 0.0, 100.0, 400.0),
        bloc(3000.0, 200.0, 100.0, 200.0),
    ]);
    assert_eq!(places, [(0.0, 0.0), (132.0, 0.0)]);
}

#[test]
fn ordre_593_une_egalite_ne_se_departage_pas_au_bruit() {
    let a = [0.0, 0.0, 100.0, 100.0];
    // Écartées de trente des deux côtés, à ce qu'une addition perd près : l'une à côté de l'autre, dans les deux sens.
    for bruit in [0.0, 1e-12, 1e-6, -1e-6] {
        let b = [130.0, 130.0 + bruit, 100.0, 100.0];
        assert_eq!((axe(&a, &b), axe(&b, &a)), (0, 0), "{bruit}");
    }
    let dessous = [130.0, 131.0, 100.0, 100.0];
    assert_eq!((axe(&a, &dessous), axe(&dessous, &a)), (1, 1));
}

#[test]
fn ordre_1_les_cas_nus() {
    assert!(resserrer(&[]).is_empty());
    let seul = [bloc(70.0, 80.0, 10.0, 10.0)];
    assert_eq!(resserrer(&seul), [(70.0, 80.0)], "seul, il reste où il est");
    let v = poses(&[bloc(5.0, 5.0, 100.0, 100.0), bloc(5.0, 5.0, 100.0, 100.0)]);
    assert!(niveau(&v).propre());
}

/// Ce qui retient `b`, cherché parmi toutes les paires : la loi telle qu'elle s'énonce.
fn par_paires(n: &Niveau, poses: &[(usize, f64)], b: usize, k: usize) -> (f64, f64) {
    let y = &n.boites[b];
    let mut plus_loin = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &(a, fin) in poses {
        let x = &n.boites[a];
        if axe(x, y) == k {
            plus_loin.0 = plus_loin.0.max(fin + n.airs[a].max(n.airs[b]));
        }
        if y[k] - (x[k] + x[k + 2]) >= 0.0 {
            plus_loin.1 = plus_loin.1.max(fin - x[k + 2]);
        }
    }
    plus_loin
}

/// **L'arbre rend ce que rendent les paires**, une à une, sur les deux axes.
#[test]
fn ordre_592_l_arbre_dit_la_meme_chose_que_les_paires() {
    for graine in 0..400 {
        let n = niveau(&au_hasard(graine));
        for k in 0..2 {
            let ordre = n.dans_l_ordre(|b| 2.0 * b[k] + b[k + 2]);
            let mut devant = Devant::de(&n.boites, &n.airs, &n.boites, k);
            let mut poses = Vec::new();
            for b in ordre {
                let attendu = par_paires(&n, &poses, b, k);
                assert_eq!(devant.retenu(b), attendu, "graine {graine}, axe {k}");
                // Une place qui ne suit pas l'ordre : la dernière posée n'est pas toujours la plus exigeante.
                let fin = n.boites[b][k + 2] + ((b * 7919) % 1000) as f64;
                devant.poser(b, fin, fin - n.boites[b][k + 2]);
                poses.push((b, fin));
            }
        }
    }
}

/// Le balai voit un contact où qu'il soit, et n'en voit aucun là où il n'y en a pas.
#[test]
fn ordre_592_le_balai_voit_chaque_contact() {
    let mut contacts = 0;
    for graine in 0..400 {
        // Serré, puis un bloc déplacé au hasard.
        let mut n = niveau(&poses(&au_hasard(graine)));
        let (qui, vers) = (graine as usize % n.boites.len(), n.boites.len() / 2);
        let pas = (graine % 97) as f64;
        (n.boites[qui][0], n.boites[qui][1]) = (n.boites[vers][0] + pas, n.boites[vers][1] - pas);
        let des_paires = (0..n.boites.len()).any(|b| {
            (0..b).any(|a| {
                let (x, y) = (&n.boites[a], &n.boites[b]);
                separe(x, y, axe(x, y), true).0 < n.airs[a].max(n.airs[b]) - RIEN
            })
        });
        assert_eq!(n.propre(), !des_paires, "graine {graine}");
        contacts += usize::from(des_paires);
    }
    assert!(
        (100..400).contains(&contacts),
        "les deux cas s'exercent : {contacts}"
    );
}

/// La place la plus proche d'un but, entre deux bornes ; à égalité, la première posée.
#[test]
fn ordre_592_le_bord_le_plus_proche() {
    let mut b = Bords::default();
    assert_eq!(b.plus_proche(5.0, (0.0, 10.0)), None);
    for p in [8.0, 2.0, 8.0, 40.0] {
        b.poser(p);
    }
    assert_eq!(
        b.plus_proche(5.0, (0.0, 10.0)),
        Some(8.0),
        "à égalité, la première"
    );
    assert_eq!(b.plus_proche(4.0, (0.0, 10.0)), Some(2.0));
    assert_eq!(
        b.plus_proche(0.0, (3.0, 10.0)),
        Some(8.0),
        "la borne écarte la plus proche"
    );
    assert_eq!(b.plus_proche(90.0, (3.0, 10.0)), Some(8.0));
    assert_eq!(b.plus_proche(5.0, (10.0, 30.0)), None);
}

/// **Écarter ne touche qu'à ce qui se recouvre** : rien ne se recouvre plus, une seconde fois ne trouve rien, et qui n'a gêné
/// personne n'a pas bougé.
#[test]
fn ordre_592_ecarter_defait_les_chevauchements_et_rien_d_autre() {
    let r = |x, y| Rect::new(x, y, 300.0, 100.0);
    assert_eq!(
        ecarter(&[r(0.0, 0.0), r(0.0, 108.0)], 32.0),
        None,
        "une légende tout près"
    );
    let trois = [r(0.0, 0.0), r(20.0, 80.0), r(5000.0, 0.0)];
    let places = ecarter(&trois, 32.0).expect("deux se recouvrent");
    assert_eq!(places, [(0.0, 0.0), (20.0, 132.0), (5000.0, 0.0)]);
    let mut exerces = 0;
    for graine in 0..400 {
        let boites: Vec<Rect> = au_hasard(graine).iter().map(|b| b.avant).collect();
        let Some(places) = ecarter(&boites, 32.0) else {
            continue;
        };
        exerces += 1;
        let apres: Vec<Rect> = (boites.iter().zip(places))
            .map(|(b, (x, y))| Rect::new(x, y, b.width, b.height))
            .collect();
        assert_eq!(ecarter(&apres, 32.0), None, "graine {graine}");
    }
    assert!(exerces > 200, "la scène exerce le cas : {exerces}");
}
