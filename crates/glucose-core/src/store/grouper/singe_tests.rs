//! Les épreuves du singe : quand la sélection se groupe, ce qu'un agent peut grouper, et les
//! lectures d'appartenance et de boîte.

use super::*;
use crate::store::agents::Refus;
use crate::types::BoardImage;

fn texte(store: &mut Store, id: &str, x: f64, y: f64) {
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::text(id, x, y, id));
}

#[test]
fn test_la_selection_ne_se_groupe_que_s_il_y_a_une_boite() {
    let mut store = Store::new("g");
    assert!(!store.peut_grouper_la_selection(), "rien de choisi");
    texte(&mut store, "a", 0.0, 0.0);
    store.set_selected_annotation_ids(vec!["a".into()]);
    assert!(store.peut_grouper_la_selection());
    // Une flèche seule n'a pas de boîte.
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0));
    store.set_selected_annotation_ids(vec!["f".into()]);
    assert!(!store.peut_grouper_la_selection());
    // Un tableau actif introuvable ne se groupe pas.
    store.set_selected_annotation_ids(vec!["a".into()]);
    store.project.active_board_id = "zzz".into();
    assert!(!store.peut_grouper_la_selection());
}

/// **La réponse courte est celle de la loi entière** : pour chaque choix d'un tableau où une membrane en porte une autre, un
/// texte et une flèche, « peut-on grouper ? » dit ce que diraient les racines et leur boîte.
#[test]
fn test_666_la_reponse_courte_dit_ce_que_dit_la_loi() {
    let mut store = Store::new("g");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::membrane("m", 0.0, 0.0, 900.0, 900.0));
    store.add_annotation(&board, Annotation::membrane("n", 50.0, 50.0, 400.0, 400.0));
    texte(&mut store, "a", 100.0, 100.0);
    store.add_annotation(&board, Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0));
    store.add_image(&board, BoardImage::new("i", 2000.0, 0.0, 10.0, 10.0));
    let noms = ["m", "n", "a", "f", "parti"];
    for masque in 0..64u32 {
        let choix = (0..5).filter(|k| masque & (1 << k) != 0);
        store.set_selected_annotation_ids(choix.map(|k| noms[k].to_string()).collect());
        let photo = if masque & 32 != 0 {
            vec!["i".to_string()]
        } else {
            Vec::new()
        };
        store.set_selected_image_ids(photo);
        let tableau = store.active_board().expect("le tableau");
        let loi = boite_du_groupe(tableau, &racines(tableau, &store.choisis_a_grouper()));
        assert_eq!(
            store.peut_grouper_la_selection(),
            loi.is_some(),
            "{masque:b}"
        );
    }
}

#[test]
fn test_un_agent_groupe_ce_qu_il_nomme_ou_apprend_pourquoi_pas() {
    let mut store = Store::new("g");
    texte(&mut store, "a", 0.0, 0.0);
    texte(&mut store, "b", 400.0, 0.0);
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::arrow("f", 0.0, 0.0, 10.0, 10.0));
    let id = store
        .grouper_pour_un_agent(&board, &["a".into(), "b".into()])
        .expect("groupé");
    assert!(!id.is_empty());
    let b = store.active_board().unwrap();
    assert_eq!(membrane_de(b, "a"), Some(id.as_str()));
    assert_eq!(membrane_de(b, "b"), Some(id.as_str()));
    assert!(b.annotations.iter().any(|a| a.id() == id));
    assert_eq!(
        store.grouper_pour_un_agent(&board, &["zzz".into()]),
        Err(Refus::NoeudInconnu("zzz".into()))
    );
    assert_eq!(
        store.grouper_pour_un_agent(&board, &["f".into()]),
        Err(Refus::RienAGrouper)
    );
}

#[test]
fn test_une_photo_a_sa_membrane_et_sa_boite_et_les_autres_les_leurs() {
    let mut board = Board::new("b", "b");
    let mut i1 = BoardImage::new("i1", 100.0, 100.0, 40.0, 30.0);
    i1.membrane_id = Some("m".into());
    let i2 = BoardImage::new("i2", 500.0, 500.0, 60.0, 20.0);
    board.images = vec![i1.clone(), i2.clone()];
    let mut t = Annotation::text("t", 7.0, 9.0, "t");
    t.set_membrane_id(Some("n".into()));
    board.annotations = vec![t.clone()];
    assert_eq!(membrane_de(&board, "i1"), Some("m"));
    assert_eq!(membrane_de(&board, "i2"), None);
    assert_eq!(membrane_de(&board, "t"), Some("n"));
    assert_eq!(membrane_de(&board, "zzz"), None);
    assert_eq!(boite_de(&board, "i1"), Some(i1.rect()));
    assert_eq!(boite_de(&board, "i2"), Some(i2.rect()));
    assert_eq!(boite_de(&board, "t"), t.rect());
    assert_eq!(boite_de(&board, "zzz"), None);
}

#[test]
fn test_une_appartenance_en_boucle_s_arrete_au_premier_retour() {
    let mut board = Board::new("b", "b");
    let mut a = Annotation::text("a", 0.0, 0.0, "a");
    a.set_membrane_id(Some("b".into()));
    let mut b = Annotation::membrane("b", 0.0, 0.0, 10.0, 10.0);
    b.set_membrane_id(Some("a".into()));
    let mut soi = Annotation::text("soi", 0.0, 0.0, "soi");
    soi.set_membrane_id(Some("soi".into()));
    board.annotations = vec![a, b, soi];
    assert_eq!(ancetres(&board, "a"), ["b"]);
    assert_eq!(ancetres(&board, "b"), ["a"]);
    assert!(ancetres(&board, "soi").is_empty());
}
