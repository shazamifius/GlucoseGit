//! Des photos posées en cascade, rassemblées sous un nom, au milieu de ce qui était déjà là.

use crate::geometry::Rect;
use crate::store::Store;
use crate::types::{Annotation, BoardImage};

const ECRAN: f64 = 16.0 / 9.0;

/// Un tableau où huit photos viennent d'arriver en cascade, et une note voisine sous leur cascade.
fn arrivee() -> (Store, String, Vec<String>) {
    arrivee_apres(vec![Annotation::text("voisine", 560.0, 150.0, "à elle")])
}

fn arrivee_apres(deja: Vec<Annotation>) -> (Store, String, Vec<String>) {
    let mut s = Store::new("essai");
    let board = s.project.active_board_id.clone();
    for a in deja {
        s.add_annotation(&board, a);
    }
    let ids: Vec<String> = (0..8).map(|i| format!("p{i}")).collect();
    for (i, id) in ids.iter().enumerate() {
        let pas = i as f64 * 28.0;
        let h = if i % 2 == 0 { 200.0 } else { 420.0 };
        s.add_image(&board, BoardImage::new(id.clone(), pas, pas, 300.0, h));
    }
    (s, board, ids)
}

fn boite(s: &Store, board: &str, id: &str) -> Rect {
    s.boite_d_un_noeud(board, id).expect("sa boîte")
}

#[test]
fn rassembler_les_photos_entrent_dans_une_membrane_a_leur_nom_sans_se_couvrir() {
    let (mut s, board, ids) = arrivee();
    let m = s
        .rassembler(&board, &ids, "Salon", ECRAN)
        .expect("une membrane");
    let Some(Annotation::Membrane { text, .. }) = s.project.annotation(&board, &m) else {
        panic!("une membrane");
    };
    assert_eq!(text.as_deref(), Some("Salon"));
    let cadre = boite(&s, &board, &m);
    for (i, a) in ids.iter().enumerate() {
        let image = s.image(&board, a).expect("la photo");
        assert_eq!(image.membrane_id.as_deref(), Some(m.as_str()));
        assert!(cadre.contains_rect(image.rect()), "{a} sort de sa membrane");
        for b in &ids[i + 1..] {
            assert!(
                !image.rect().overlaps(boite(&s, &board, b)),
                "{a} couvre {b}"
            );
        }
    }
}

#[test]
fn rassembler_ce_qui_etait_la_ne_bouge_pas_n_entre_pas_et_ne_se_couvre_pas() {
    // L'une à côté, l'autre sous la main.
    let deja = [("a_cote", 560.0, 150.0), ("sous", 40.0, 40.0)];
    let (mut s, board, ids) = arrivee_apres(
        deja.map(|(id, x, y)| Annotation::text(id, x, y, "à elle"))
            .into(),
    );
    let avant = deja.map(|(id, ..)| s.project.annotation(&board, id).cloned());
    let m = s
        .rassembler(&board, &ids, "Salon", ECRAN)
        .expect("une membrane");
    assert_eq!(
        deja.map(|(id, ..)| s.project.annotation(&board, id).cloned()),
        avant
    );
    let cadre = boite(&s, &board, &m);
    for (id, ..) in deja {
        assert!(
            !cadre.overlaps(boite(&s, &board, id)),
            "la membrane couvre « {id} »"
        );
    }
}

#[test]
fn rassembler_dans_une_membrane_la_fait_grandir() {
    let grande = Annotation::membrane("grande", -50.0, -50.0, 400.0, 320.0);
    let (mut s, board, ids) = arrivee_apres(vec![grande]);
    assert_eq!(
        s.image(&board, &ids[0])
            .and_then(|i| i.membrane_id.as_deref()),
        Some("grande")
    );
    let m = s
        .rassembler(&board, &ids, "Salon", ECRAN)
        .expect("une membrane");
    let neuve = s.project.annotation(&board, &m).expect("elle");
    assert_eq!(neuve.membrane_id(), Some("grande"));
    assert!(boite(&s, &board, "grande").contains_rect(boite(&s, &board, &m)));
}

#[test]
fn rassembler_rien_ne_pose_rien() {
    let (mut s, board, _) = arrivee();
    let avant = s.project.clone();
    assert_eq!(s.rassembler(&board, &[], "Salon", ECRAN), None);
    assert_eq!(
        s.rassembler(&board, &["absent".into()], "Salon", ECRAN),
        None
    );
    assert_eq!(s.project, avant);
}
