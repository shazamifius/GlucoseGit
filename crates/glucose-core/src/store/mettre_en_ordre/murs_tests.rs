//! ORDRE-3 : ce qui est verrouillé ne bouge pas, le reste se range autour, et ce qui reste se compte.

use super::super::tests::{au_hasard, avec, boite, discussion, fleche, membrane, savoir, texte};
use super::super::{calculer, EnOrdre};
use super::*;
use crate::hasard::Hasard;
use crate::store::Store;
use crate::types::BoardImage;

fn verrouillee(s: &mut Store, id: &str, r: Rect) {
    let mut p = BoardImage::new(
        id,
        r.left + r.width / 2.0,
        r.top + r.height / 2.0,
        r.width,
        r.height,
    );
    p.locked = true;
    s.project.boards[0].images.push(p);
}

fn ranger(s: &mut Store) -> EnOrdre {
    let tableau = s.project.boards[0].clone();
    let ordre = calculer(&tableau, &savoir(s), &[]).expect("un rangement");
    assert!(s.appliquer_l_ordre(&tableau.id, &ordre));
    ordre
}

fn carre(x: f64, y: f64) -> Rect {
    Rect::new(x, y, 100.0, 100.0)
}

fn en_colonne(s: &Store, noms: &[&str]) -> bool {
    noms.windows(2).all(|p| {
        let (a, b) = (boite(s, p[0]), boite(s, p[1]));
        (a.left - b.left).abs() < 0.01 && a.bottom() < b.top
    })
}

/// **Deux photos verrouillées aux deux bouts du tableau n'empêchent rien** : ce qui est entre elles se range, elles restent.
#[test]
fn mur_596_deux_photos_eloignees_laissent_ranger_le_reste() {
    for combien in 0..4 {
        let (mut s, _) = avec(discussion(None));
        let coins = [(-3000.0, -3000.0), (6000.0, 6000.0), (6000.0, -3000.0)];
        for (k, (x, y)) in coins.into_iter().take(combien).enumerate() {
            verrouillee(&mut s, &format!("p{k}"), carre(x, y));
        }
        let avant = s.project.boards[0].images.clone();
        let ordre = ranger(&mut s);
        assert_eq!((ordre.fils, ordre.tenus), (1, 0), "{combien} photos");
        assert!(
            en_colonne(&s, &["q1", "r1", "q2", "r2"]),
            "{combien} photos"
        );
        assert_eq!(s.project.boards[0].images, avant);
    }
}

/// **Une photo verrouillée au milieu du chemin** : la colonne qui la couvrirait descend dessous.
#[test]
fn mur_596_une_colonne_descend_sous_le_mur() {
    let (mut s, _) = avec(discussion(None));
    verrouillee(&mut s, "grande", Rect::new(-4000.0, 0.0, 900.0, 900.0));
    ranger(&mut s);
    let q1 = boite(&s, "q1");
    let (mut s, _) = avec(discussion(None));
    verrouillee(&mut s, "grande", Rect::new(-4000.0, 0.0, 900.0, 900.0));
    // Là où la question se serait posée, et loin de tout ce qui y est aujourd'hui.
    let chemin = Rect::new(q1.left + 50.0, q1.top + 250.0, 100.0, 100.0);
    verrouillee(&mut s, "chemin", chemin);
    let ordre = ranger(&mut s);
    assert_eq!((ordre.fils, ordre.tenus), (1, 0));
    assert!(en_colonne(&s, &["q1", "r1", "q2", "r2"]));
    assert!(boite(&s, "q1").top >= chemin.bottom() + MARGE - 0.01);
}

/// **Un fil qui tient une photo verrouillée se range autour d'elle** : elle ne bouge pas, il se met à sa hauteur.
#[test]
fn mur_596_un_fil_se_range_autour_de_sa_photo() {
    let mut tout = discussion(None);
    tout.push(fleche("f9", "r1", "p", ""));
    let (mut s, _) = avec(tout);
    verrouillee(&mut s, "p", carre(3000.0, 3000.0));
    let ordre = ranger(&mut s);
    assert_eq!((ordre.fils, ordre.a_cheval, ordre.tenus), (1, 0, 0));
    assert_eq!(boite(&s, "p"), carre(3000.0, 3000.0));
    assert!(en_colonne(&s, &["q1", "r1", "p", "q2", "r2"]));
    assert_eq!(ranger(&mut s).places, Vec::new(), "une seconde fois");
}

/// **Il reste, et se compte**, quand c'est impossible : deux photos verrouillées que la même colonne ne peut pas aligner ; une
/// photo verrouillée sur son chemin ; un message posé sur l'une d'elles ; une membrane qui en porte une.
#[test]
fn mur_596_ce_qui_est_impossible_reste_et_se_compte() {
    for cas in 0..4 {
        let dans = (cas == 3).then_some("m");
        let mut tout = discussion(dans);
        if cas < 2 {
            tout.push(fleche("f9", "r1", "p", ""));
        }
        if cas == 0 {
            tout.push(fleche("f8", "r2", "p2", ""));
        }
        if cas == 3 {
            tout.push(membrane("m", Rect::new(0.0, 0.0, 6000.0, 6000.0), None));
        }
        let (mut s, _) = avec(tout);
        let ou = if cas == 2 {
            carre(1000.0, 200.0)
        } else {
            carre(3000.0, 3000.0)
        };
        verrouillee(&mut s, "p", ou);
        match cas {
            0 => verrouillee(&mut s, "p2", carre(5000.0, 100.0)),
            1 => verrouillee(&mut s, "autre", carre(3000.0, 2700.0)),
            _ => {}
        }
        s.project.boards[0]
            .images
            .iter_mut()
            .for_each(|i| i.membrane_id = dans.map(str::to_string));
        let ordre = ranger(&mut s);
        assert_eq!(
            (ordre.fils, ordre.a_cheval, ordre.tenus),
            (0, 0, 1),
            "cas {cas}"
        );
        assert_eq!(ordre.places, Vec::new(), "cas {cas}");
    }
}

/// Déjà en colonne sous une photo verrouillée posée dessus, il n'y a rien à dire.
#[test]
fn mur_596_deja_en_colonne_rien_ne_se_compte() {
    let (mut s, _) = avec(discussion(None));
    ranger(&mut s);
    let q1 = boite(&s, "q1");
    verrouillee(&mut s, "p", carre(q1.left + 20.0, q1.top + 20.0));
    let ordre = ranger(&mut s);
    assert_eq!((ordre.places, ordre.tenus), (Vec::new(), 0));
}

/// **Ce qui est posé sur elle, et sur ce qui est posé sur elle, ne bouge pas** ; la note d'à côté, oui.
#[test]
fn mur_596_ce_qui_est_pose_dessus_reste() {
    let mut tout = discussion(None);
    tout.push(texte("dessus", (5050.0, 5050.0), None));
    tout.push(texte("dessus-encore", (5500.0, 5200.0), None));
    tout.push(texte("dessus-toujours", (6000.0, 5350.0), None));
    tout.push(texte("loin", (9000.0, 9000.0), None));
    let (mut s, _) = avec(tout);
    verrouillee(&mut s, "p", carre(5000.0, 5000.0));
    verrouillee(&mut s, "p2", carre(-9000.0, 0.0));
    let avant = ["dessus", "dessus-encore", "dessus-toujours", "loin"].map(|i| boite(&s, i));
    ranger(&mut s);
    let ici = ["dessus", "dessus-encore", "dessus-toujours", "loin"].map(|i| boite(&s, i));
    assert_eq!(ici[..3], avant[..3]);
    assert_ne!(ici[3], avant[3]);
}

/// **Au hasard, la moitié des photos verrouillées** : rien de verrouillé ne bouge, ce qui bouge ne recouvre rien, et une seconde
/// fois ne bouge plus rien.
#[test]
fn mur_596_au_hasard() {
    let (mut bouges, mut tenus, mut fils) = (0, 0, 0);
    for graine in 0..500 {
        let mut s = au_hasard(graine);
        let mut h = Hasard::de(graine + 50_000);
        for k in 0..2 + h.sous(8) {
            let (x, y) = (h.sous(9000) as f64, h.sous(9000) as f64);
            verrouillee(&mut s, &format!("mur{k}"), Rect::new(x, y, 300.0, 200.0));
        }
        let avant = s.project.boards[0].clone();
        let ordre = ranger(&mut s);
        let ici = s.project.boards[0].clone();
        for (a, b) in avant
            .images
            .iter()
            .zip(&ici.images)
            .filter(|(a, _)| a.locked)
        {
            assert_eq!(a, b, "graine {graine}");
        }
        let arbre = Arbre::de(&ici);
        let ont_bouge: HashSet<&str> = ordre.places.iter().map(|p| p.0.as_str()).collect();
        for (n, &i) in arbre.racines.iter().enumerate() {
            for &j in &arbre.racines[n + 1..] {
                let (a, b) = (arbre.noeuds[i].id, arbre.noeuds[j].id);
                let neuf = ont_bouge.contains(a) || ont_bouge.contains(b);
                assert!(
                    !neuf || !arbre.encre(i).overlaps(arbre.encre(j)),
                    "graine {graine} : {a} sur {b}"
                );
            }
        }
        let encore = calculer(&ici, &savoir(&s), &[]).expect("rangé");
        assert_eq!(
            encore.places,
            Vec::new(),
            "graine {graine} : ça bouge encore"
        );
        assert_eq!(encore.tenus, ordre.tenus, "graine {graine}");
        bouges += ordre.places.len();
        tenus += ordre.tenus;
        fils += ordre.fils;
    }
    assert!(
        bouges > 5000 && tenus > 5 && fils > 40,
        "{bouges} {tenus} {fils}"
    );
}
