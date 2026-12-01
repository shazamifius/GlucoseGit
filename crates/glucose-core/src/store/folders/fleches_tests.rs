//! Une flèche suit ses bouts quand un dossier se crée par-dessus (graine 6813 du singe, fiche 230 § 4).

use crate::store::Store;
use crate::types::{Annotation, BoardImage, CanvasFolder};

/// Deux textes, A en (0, 0) et B en (1000, 0), et la flèche `f` de A vers B, posée en (400, 0).
fn deux_textes_relies() -> (Store, String) {
    let mut store = Store::new("fleches");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::text("A", 0.0, 0.0, "a"));
    store.add_annotation(&board, Annotation::text("B", 1000.0, 0.0, "b"));
    let mut f = Annotation::arrow("f", 400.0, 0.0, 600.0, 0.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some("A".into()), Some("B".into()));
    }
    store.add_annotation(&board, f);
    (store, board)
}

/// Un dossier en (x, -50), de 300 sur 100 : il prend ce dont le coin y tombe.
fn dossier_en(store: &mut Store, board: &str, x: f64) -> (String, String) {
    let mut d = CanvasFolder::new("d", "Dossier", "");
    (d.x, d.y, d.width, d.height) = (x, -50.0, 300.0, 100.0);
    store.create_folder(board, d);
    let enfant = store.active_board().unwrap().folders[0]
        .child_board_id
        .clone();
    ("d".into(), enfant)
}

fn ids(store: &Store, board: &str) -> Vec<String> {
    let b = store.project.boards.iter().find(|b| b.id == board).unwrap();
    b.annotations.iter().map(|a| a.id().to_string()).collect()
}

fn bouts(store: &Store, board: &str) -> (Option<String>, Option<String>) {
    let b = store.project.boards.iter().find(|b| b.id == board).unwrap();
    match b.annotations.iter().find(|a| a.id() == "f") {
        Some(Annotation::Arrow {
            source_id,
            target_id,
            ..
        }) => (source_id.clone(), target_id.clone()),
        _ => panic!("la flèche n'est plus sur {board}"),
    }
}

#[test]
fn test_fold_fleche_sans_ses_bouts_reste_dehors() {
    let (mut store, board) = deux_textes_relies();
    let (_, enfant) = dossier_en(&mut store, &board, 300.0);
    assert!(
        ids(&store, &enfant).is_empty(),
        "la flèche est partie seule"
    );
    assert_eq!(bouts(&store, &board), (Some("A".into()), Some("B".into())));
}

#[test]
fn test_fold_un_bout_dedans_se_rebranche_sur_le_dossier_et_ctrl_z_le_defait() {
    let (mut store, board) = deux_textes_relies();
    let (dossier, enfant) = dossier_en(&mut store, &board, -100.0);
    assert_eq!(ids(&store, &enfant), ["A"]);
    assert_eq!(bouts(&store, &board), (Some(dossier), Some("B".into())));
    assert!(store.undo(), "un seul geste");
    assert_eq!(ids(&store, &board), ["A", "B", "f"]);
    assert_eq!(bouts(&store, &board), (Some("A".into()), Some("B".into())));
}

#[test]
fn test_fold_les_deux_bouts_dedans_emportent_la_fleche() {
    let (mut store, board) = deux_textes_relies();
    let mut d = CanvasFolder::new("d", "Dossier", "");
    (d.x, d.y, d.width, d.height) = (-100.0, -50.0, 1200.0, 100.0);
    store.create_folder(&board, d);
    let enfant = store.active_board().unwrap().folders[0]
        .child_board_id
        .clone();
    assert_eq!(ids(&store, &enfant), ["A", "B", "f"]);
    assert!(ids(&store, &board).is_empty());
}

/// La graine 5629 : une flèche qui en relie une autre. Celle qui entre dans le dossier fait
/// entrer la suivante ; sinon elle visait une flèche absente.
#[test]
fn test_fold_une_fleche_qui_vise_une_fleche_entre_avec_elle() {
    let mut store = Store::new("chaine");
    let board = store.project.active_board_id.clone();
    store.add_annotation(&board, Annotation::text("A", 0.0, 0.0, "a"));
    store.add_annotation(&board, Annotation::arrow("libre", 20.0, 20.0, 60.0, 20.0));
    let mut g = Annotation::arrow("g", 30.0, 10.0, 50.0, 10.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut g
    {
        (*source_id, *target_id) = (Some("A".into()), Some("libre".into()));
    }
    store.add_annotation(&board, g);
    let (_, enfant) = dossier_en(&mut store, &board, -100.0);
    assert_eq!(ids(&store, &enfant), ["A", "libre", "g"]);
    assert!(ids(&store, &board).is_empty());
}

/// La graine 13329 : supprimer un dossier emporte les flèches qui en partent ou y arrivent,
/// et celles qui visent ces flèches ; `Ctrl+Z` rend tout.
#[test]
fn test_supprimer_un_dossier_emporte_ses_fleches_et_ctrl_z_les_rend() {
    let mut store = Store::new("suppression");
    let board = store.project.active_board_id.clone();
    let mut d = CanvasFolder::new("d", "Dossier", "");
    (d.x, d.y) = (5000.0, 5000.0);
    store.create_folder(&board, d);
    let mut f = Annotation::arrow("f", 0.0, 0.0, 50.0, 0.0);
    let mut g = Annotation::arrow("g", 0.0, 10.0, 50.0, 10.0);
    for (a, s, t) in [(&mut f, "d", ""), (&mut g, "f", "")] {
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = a
        {
            (*source_id, *target_id) = (Some(s.into()), (!t.is_empty()).then(|| t.to_string()));
        }
    }
    store.add_annotation(&board, f);
    store.add_annotation(&board, g);
    store.remove_folders(&board, &["d"]);
    assert!(ids(&store, &board).is_empty());
    assert!(store.undo());
    assert_eq!(ids(&store, &board), ["f", "g"]);
}

/// Une flèche du tableau parent qui visait une photo rangée dans le dossier : le dossier parti, la
/// photo l'est aussi, et la flèche ne doit pas rester sur un absent (le singe à deux, graine 483).
#[test]
fn test_supprimer_un_dossier_emporte_les_fleches_vers_son_contenu_et_ctrl_z_les_rend() {
    let mut store = Store::new("suppression-contenu");
    let board = store.project.active_board_id.clone();
    store.add_image(&board, BoardImage::new("i", 10.0, 10.0, 50.0, 50.0));
    let mut d = CanvasFolder::new("d", "Dossier", "");
    (d.x, d.y, d.width, d.height) = (0.0, 0.0, 300.0, 300.0);
    store.create_folder(&board, d); // il aspire la photo
    let mut f = Annotation::arrow("f", 400.0, 0.0, 450.0, 0.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some("i".into()), None);
    }
    store.add_annotation(&board, f);
    assert_eq!(ids(&store, &board), ["f"]);
    store.remove_folders(&board, &["d"]);
    assert!(ids(&store, &board).is_empty(), "la flèche visait un absent");
    assert!(store.undo());
    assert_eq!(ids(&store, &board), ["f"]);
}
