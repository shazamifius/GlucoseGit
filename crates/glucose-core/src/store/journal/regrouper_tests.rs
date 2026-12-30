//! 🐞 529 — un geste regroupé en pas dit exactement ce qu'il disait case par case.

use super::super::{Journal, Main};
use super::*;
use crate::hasard::Hasard;
use crate::types::{BoardImage, Project};

/// Une place comme une IA en donne : trois décimales.
fn place(h: &mut Hasard) -> (f64, f64) {
    let mut v = || (h.reel() * 2_000_000.0).round() / 1000.0;
    (v(), v())
}

fn note(h: &mut Hasard, id: &str) -> Annotation {
    let ((x, y), (x2, y2)) = (place(h), place(h));
    match h.sous(2) {
        0 => Annotation::text(id, x, y, id),
        _ => Annotation::arrow(id, x, y, x2, y2),
    }
}

/// Cette note change sur place.
fn changer(p: &mut Project, rang: usize, f: impl FnOnce(&mut Annotation)) -> Edit {
    let b = &mut p.boards[0];
    let avant = b.annotations[rang].clone();
    f(&mut b.annotations[rang]);
    Edit::Annotation {
        board: b.id.clone(),
        slot: Slot::changed(rang, avant, b.annotations[rang].clone()),
    }
}

/// Un changement au hasard, fait dans le document et rendu tel que le journal l'écrit.
fn au_hasard(h: &mut Hasard, p: &mut Project, k: usize) -> Edit {
    let (n, photos) = (p.boards[0].annotations.len(), p.boards[0].images.len());
    let (rang, vers) = (h.sous(n), place(h));
    // Deux vecteurs partagés, pour que des pas se rejoignent.
    let (dx, dy) = [(24.0, -8.0), (0.1, 310.7)][h.sous(2)];
    match h.sous(10) {
        0..=2 => changer(p, rang, |a| a.translate(dx, dy)),
        3 => changer(p, rang, |a| a.translate(vers.0 - a.x(), vers.1 - a.y())),
        4 => changer(p, rang, |a| match a {
            Annotation::Arrow { x2, y2, .. } => (*x2, *y2) = (*x2 + dx, *y2 + dy),
            autre => autre.translate(dx, dy),
        }),
        5 => changer(p, rang, |a| match a {
            Annotation::Text { width, .. } => *width = Some(vers.0),
            autre => autre.translate(dx, dy),
        }),
        6 | 7 => {
            let (rang, b) = (h.sous(photos), &mut p.boards[0]);
            let avant = b.images[rang].clone();
            b.images[rang].x += dx;
            b.images[rang].y += dy;
            Edit::Image {
                board: b.id.clone(),
                slot: Slot::changed(rang, avant, b.images[rang].clone()),
            }
        }
        8 if n > 2 => Edit::Annotation {
            board: p.boards[0].id.clone(),
            slot: Slot::removed(rang, p.boards[0].annotations.remove(rang)),
        },
        _ => {
            let neuve = note(h, &format!("neuve-{k}"));
            p.boards[0].annotations.insert(rang, neuve.clone());
            Edit::Annotation {
                board: p.boards[0].id.clone(),
                slot: Slot::inserted(rang, neuve),
            }
        }
    }
}

fn dit(p: &Project) -> String {
    format!("{:?}", p.boards)
}

fn combien_de_pas(tx: &Transaction) -> usize {
    let pas = |e: &&Edit| matches!(e, Edit::Translation { .. });
    tx.edits.iter().filter(pas).count()
}

/// **Au bit près, à l'aller et au retour**, quoi que le geste ait fait d'autre : poser, retirer, retailler, tirer un bout.
#[test]
fn pas_529_regroupe_un_geste_dit_la_meme_chose_au_bit_pres() {
    let (mut pas, mut cases) = (0, 0);
    for graine in 0..2000 {
        let mut h = Hasard::de(graine);
        let mut p = Project::new("x");
        p.boards[0].annotations = (0..8).map(|k| note(&mut h, &format!("n{k}"))).collect();
        p.boards[0].images = (0..4)
            .map(|k| {
                let (x, y) = place(&mut h);
                BoardImage::new(format!("p{k}"), x, y, 100.0, 80.0)
            })
            .collect();
        let depart = p.clone();
        let edits = (0..12).map(|k| au_hasard(&mut h, &mut p, k)).collect();
        let mut tx = Transaction { edits };
        tx.fondre();
        tx.regrouper_les_pas();
        pas += combien_de_pas(&tx);
        cases += tx.edits.len() - combien_de_pas(&tx);
        let mut la = depart.clone();
        assert!(tx.apply(&mut la), "graine {graine} : le geste s'applique");
        assert_eq!(dit(&la), dit(&p), "graine {graine} : l'aller");
        assert!(
            tx.inverse().apply(&mut la),
            "graine {graine} : il se défait"
        );
        assert_eq!(dit(&la), dit(&depart), "graine {graine} : le retour");
    }
    assert!(
        pas > 2000 && cases > 2000,
        "l'essai essaie : {pas} pas, {cases} cases"
    );
}

fn un_texte(id: &str, x: f64) -> Annotation {
    Annotation::text(id, x, 0.0, "mot ".repeat(500))
}

fn case(rang: usize, avant: Annotation, apres: Annotation) -> Edit {
    Edit::Annotation {
        board: "main".into(),
        slot: Slot::changed(rang, avant, apres),
    }
}

/// **Un pas par vecteur**, et la flèche tenue par ce qui bouge le suit par son bout.
#[test]
fn pas_529_cent_noeuds_d_un_meme_vecteur_font_un_pas() {
    let mut edits: Vec<Edit> = (0..100)
        .map(|k| {
            let x = k as f64;
            case(k, un_texte("t", x), un_texte("t", x + 5.0))
        })
        .collect();
    edits.push(case(
        100,
        Annotation::arrow("f", 1.0, 2.0, 3.0, 4.0),
        Annotation::arrow("f", 1.0, 2.0, 8.0, 4.0),
    ));
    let mut tx = Transaction { edits };
    tx.regrouper_les_pas();
    let cible = Bouts {
        origine: false,
        cible: true,
    };
    let voulu = Edit::Translation {
        board: "main".into(),
        delta: (5.0, 0.0),
        images: Vec::new(),
        annotations: (0..100).collect(),
        folders: Vec::new(),
        bouts: vec![(100, cible)],
    };
    assert_eq!(tx.edits, vec![voulu]);
}

/// **Une case déjà changée ne remonte pas devant son changement** : deux éditions que la fusion laisse distinctes, parce que
/// le nœud y a pris un autre nom.
#[test]
fn pas_529_une_case_revue_garde_son_tour() {
    let mut p = Project::new("x");
    let board = p.boards[0].id.clone();
    p.boards[0].annotations = vec![un_texte("a", 0.0), un_texte("b", 10.0)];
    let a = |rang, avant, apres| {
        let mut e = case(rang, avant, apres);
        if let Edit::Annotation { board: b, .. } = &mut e {
            b.clone_from(&board);
        }
        e
    };
    let edits = vec![
        a(0, un_texte("a", 0.0), un_texte("a", 5.0)),
        a(1, un_texte("b", 10.0), un_texte("c", 40.0)),
        a(1, un_texte("c", 40.0), un_texte("c", 45.0)),
    ];
    let mut tx = Transaction { edits };
    tx.regrouper_les_pas();
    assert!(tx.apply(&mut p));
    let xs: Vec<f64> = p.boards[0].annotations.iter().map(Annotation::x).collect();
    assert_eq!(xs, [5.0, 45.0]);
}

/// **Seul le geste d'une IA se regroupe** : ce que la main retouche nœud par nœud, l'IA de Glucose le lit case par case
/// (RECTIF-1).
#[test]
fn pas_529_la_main_garde_ses_cases() {
    for (main, pas) in [(Main::Humain, 0), (Main::Agent("Nova".into()), 1)] {
        let mut journal = Journal::new(10);
        journal.main = main.clone();
        journal.begin();
        journal.record(case(0, un_texte("a", 0.0), un_texte("a", 5.0)));
        assert!(journal.end());
        let ecrits = journal.prendre_les_ecrits();
        assert_eq!(ecrits.len(), 1);
        assert_eq!(combien_de_pas(&ecrits[0]), pas, "{main:?}");
    }
}
