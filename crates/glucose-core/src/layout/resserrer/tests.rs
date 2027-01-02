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

/// Des notes à leurs tailles, loin les unes des autres : ce qu'une main pose.
fn eparses(graine: u64) -> Vec<ASerrer> {
    let mut h = Hasard::de(graine);
    let n = 2 + h.sous(14);
    (0..n)
        .map(|_| {
            let (x, y) = (h.reel() * 6_000.0, h.reel() * 4_000.0);
            bloc(x, y, 130.0 + h.reel() * 200.0, 52.0 + h.reel() * 90.0)
        })
        .collect()
}

/// **Le document de Malo** (🐞 610) : une grande membrane, le mot d'accueil, une note, et deux idées l'une sous l'autre, à
/// l'écart. Tout se resserre ; les deux idées aussi, l'une sous l'autre.
#[test]
fn voisins_610_deux_idees_a_l_ecart_restent_l_une_sous_l_autre() {
    let v = poses(&[
        bloc(-590.0, -1130.0, 567.0, 1398.0),
        bloc(0.0, 0.0, 470.0, 267.0),
        bloc(1370.0, 42.0, 184.0, 52.0),
        bloc(4006.0, 1494.0, 211.0, 52.0),
        bloc(4006.0, 1903.0, 191.0, 52.0),
    ]);
    let (haute, basse) = (v[3].avant, v[4].avant);
    assert_eq!(haute.left, basse.left, "au même bord");
    assert_eq!(basse.top - haute.bottom(), 32.0, "l'écart se resserre");
    let n = niveau(&v);
    assert!(n.total(0) < 1_600.0 && n.total(1) < 1_400.0, "tout se voit");
}

/// **Trois notes à écarts égaux sont voisines deux à deux** : la colonne reste une colonne.
#[test]
fn voisins_610_une_colonne_a_l_ecart_reste_une_colonne() {
    let en_colonne = |k: usize| bloc(5000.0, 2000.0 + 400.0 * k as f64, 200.0, 50.0);
    let mut blocs = vec![
        bloc(0.0, 0.0, 600.0, 3000.0),
        bloc(900.0, 0.0, 600.0, 300.0),
    ];
    blocs.extend((0..3).map(en_colonne));
    let v = poses(&blocs);
    for k in 3..5 {
        let (dessus, dessous) = (v[k - 1].avant, v[k].avant);
        assert_eq!(dessus.left, dessous.left);
        assert_eq!(dessous.top - dessus.bottom(), 32.0);
    }
}

/// **Au hasard** : deux voisins qui ne se recouvraient pas ne s'éloignent jamais ; rien ne se recouvre, et une seconde fois rien
/// ne bouge.
#[test]
fn voisins_610_au_hasard_aucun_ne_s_eloigne() {
    let mut vus = 0;
    // 1871 et 2193 : un tour de plus en éloignerait deux, et il faut reprendre du départ.
    for graine in (0..400).chain([1_871, 2_193]) {
        for avant in [au_hasard(graine), eparses(graine), pareilles(graine)] {
            let apres = poses(&avant);
            let (n, m) = (niveau(&avant), niveau(&apres));
            assert!(m.propre(), "graine {graine} : ça se recouvre");
            for (a, b, ecart) in voisins::voisins(&n.boites, &n.airs) {
                let permis = ecart.max(n.airs[a]).max(n.airs[b]) + RIEN;
                let neuf = separe_de(&m.boites[a], &m.boites[b]);
                vus += usize::from(ecart >= 0.0);
                assert!(
                    ecart < 0.0 || neuf <= permis,
                    "graine {graine} : {a} et {b}, de {ecart} à {neuf}"
                );
            }
            for (a, b) in m.boites.iter().zip(&niveau(&poses(&apres)).boites) {
                let bouge = (a[0] - b[0]).abs() + (a[1] - b[1]).abs();
                assert!(bouge < RIEN, "graine {graine} : bouge encore de {bouge}");
            }
        }
    }
    assert!(vus > 800, "trop peu de voisins vus : {vus}");
}

/// Les voisins se trouvent sans regarder toutes les paires ; ce sont les mêmes.
#[test]
fn voisins_610_les_memes_que_par_paires() {
    for graine in 0..400 {
        for blocs in [au_hasard(graine), eparses(graine)] {
            let n = niveau(&blocs);
            let qui = 0..n.boites.len();
            let pres = |a: usize| {
                let autres = qui.clone().filter(move |b| *b != a);
                let ecarts = autres.map(|b| separe_de(&n.boites[a], &n.boites[b]));
                ecarts.fold(f64::INFINITY, f64::min)
            };
            let mut attendus = Vec::new();
            for a in qui.clone() {
                for b in a + 1..n.boites.len() {
                    if separe_de(&n.boites[a], &n.boites[b]) <= pres(a).min(pres(b)) + RIEN {
                        attendus.push((a, b));
                    }
                }
            }
            let trouves: Vec<_> = (voisins::voisins(&n.boites, &n.airs).iter())
                .map(|c| (c.0, c.1))
                .collect();
            assert_eq!(trouves, attendus, "graine {graine}");
        }
    }
}

/// Des notes toutes de la même taille, et un grand bloc : les égalités abondent.
fn pareilles(graine: u64) -> Vec<ASerrer> {
    let mut h = Hasard::de(graine);
    let n = 3 + h.sous(10);
    let mut blocs: Vec<ASerrer> = (0..n)
        .map(|_| bloc(h.reel() * 5_000.0, h.reel() * 4_000.0, 600.0, 200.0))
        .collect();
    blocs[0] = ASerrer {
        air: 145.570_227_71,
        ..bloc(
            blocs[0].avant.left,
            blocs[0].avant.top,
            1_500.0,
            975.467_256_5,
        )
    };
    blocs
}

/// **Déplacé d'un pas quelconque, un niveau rangé le reste** : les mêmes places à ce qu'une addition perd près, et un départage ne
/// fait rien basculer. Une membrane qui bouge emporte ainsi son dedans, et un second « Ranger » n'y trouvait pas la même chose.
/// `GRAINES=14500` pour une longue course : vingt-neuf mille tableaux.
#[test]
fn voisins_610_deplace_il_reste_range() {
    // Les dernières basculaient, jugées par la recherche entière.
    let connues = [
        1_599, 5_958, 6_633, 9_937, 13_809, 14_106, 14_361, 15_386, 18_915,
    ];
    let graines = std::env::var("GRAINES").ok().and_then(|g| g.parse().ok());
    for graine in (0..graines.unwrap_or(600)).chain(connues) {
        for (sorte, avant) in [
            ("pareilles", pareilles(graine)),
            ("éparses", eparses(graine)),
        ] {
            let mut apres = poses(&avant);
            let mut h = Hasard::de(graine + 9);
            let (dx, dy) = (h.reel() * 9_999.1, h.reel() * 9_999.1);
            for b in &mut apres {
                b.avant.left += dx;
                b.avant.top += dy;
            }
            // Le coin de l'ensemble revient à l'origine s'il bouge : seules comptent les places entre elles.
            let coin = |v: &[ASerrer]| {
                let n = niveau(v).a_l_origine();
                n.boites
            };
            for (a, b) in coin(&apres).iter().zip(&coin(&poses(&apres))) {
                let bouge = (a[0] - b[0]).abs() + (a[1] - b[1]).abs();
                assert!(bouge < RIEN, "{sorte} {graine} : bouge encore de {bouge}");
            }
        }
    }
}
