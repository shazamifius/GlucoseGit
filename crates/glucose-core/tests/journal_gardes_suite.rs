//! JRN — les gardes du journal et de l'annulation, que le singe disait aveugles (cargo-mutants).

use glucose_core::store::journal::{Edit, Slot, Transaction};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, BoardImage, CanvasFolder, Domain};

fn photo(id: &str) -> BoardImage {
    BoardImage::new(id, 0.0, 0.0, 10.0, 10.0)
}

fn texte(id: &str) -> Annotation {
    Annotation::Text {
        id: id.to_string(),
        x: 0.0,
        y: 0.0,
        width: Some(100.0),
        height: Some(40.0),
        text: "t".to_string(),
        font_size: None,
        color: None,
        cursor_pos: None,
        source_file: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
        libre: false,
    }
}

/// **Un geste dit les images qu'il pose, et sur quel tableau** : c'est par là que leurs octets
/// entrent dans le fichier. Une image retirée n'est pas posée ; un tableau rétabli pose les siennes.
#[test]
fn test_jrn_un_geste_dit_les_images_qu_il_pose_et_ou() {
    let mut tableau = Store::new("t").project.boards[0].clone();
    tableau.id = "autre".into();
    tableau.images = vec![photo("C")];
    let geste = Transaction {
        edits: vec![
            Edit::Image {
                board: "main".into(),
                slot: Slot::inserted(0, photo("A")),
            },
            Edit::Image {
                board: "main".into(),
                slot: Slot::removed(0, photo("B")),
            },
            Edit::Board {
                slot: Slot::inserted(1, tableau),
            },
        ],
    };
    let ou: Vec<(&str, &str)> = geste
        .images_posees_et_ou()
        .into_iter()
        .map(|(b, i)| (b, i.id.as_str()))
        .collect();
    assert_eq!(ou, [("main", "A"), ("autre", "C")]);
    let posees: Vec<&str> = geste
        .images_posees()
        .into_iter()
        .map(|i| i.id.as_str())
        .collect();
    assert_eq!(posees, ["A", "C"]);
}

/// **Annuler et rétablir ne se proposent que quand il y a quelque chose à faire.**
#[test]
fn test_jrn_annuler_et_retablir_disent_ce_qui_est_possible() {
    let mut store = Store::new("t");
    assert!(!store.can_undo() && !store.can_redo());
    assert!(!store.journal.can_undo());
    store.add_annotation("main", texte("T"));
    assert!(store.can_undo() && !store.can_redo());
    assert!(store.journal.can_undo());
    assert!(store.undo());
    assert!(!store.can_undo() && store.can_redo());
}

/// **Annuler la pose d'un dossier choisi le sort de la sélection, et lui seul.**
#[test]
fn test_jrn_un_dossier_retire_quitte_la_selection_et_lui_seul() {
    let mut store = Store::new("t");
    store.create_folder("main", CanvasFolder::new("F1", "un", ""));
    store.create_folder("main", CanvasFolder::new("F2", "deux", ""));
    store.selected_folder_ids = vec!["F1".to_string(), "F2".to_string()].into();
    assert!(store.undo());
    let reste: Vec<&str> = store
        .selected_folder_ids
        .iter()
        .map(String::as_str)
        .collect();
    assert_eq!(reste, ["F1"]);
}

/// **Une disposition ne journalise que ce qu'elle a changé, et Ctrl+Z le remet.**
#[test]
fn test_jrn_une_disposition_remet_l_annotation_deplacee() {
    let mut store = Store::new("t");
    store.add_annotation("main", texte("T"));
    store.add_annotation("main", texte("U"));
    let avant = store.project.boards[0].annotations.clone();
    store.mutate_board_layout("main", |b| {
        if let Annotation::Text { x, .. } = &mut b.annotations[0] {
            *x = 500.0;
        }
    });
    let apres = store.project.boards[0].annotations.clone();
    assert_ne!(avant, apres);
    assert!(store.undo());
    assert_eq!(store.project.boards[0].annotations, avant);
    assert!(store.redo());
    assert_eq!(store.project.boards[0].annotations, apres);
}

/// **Un geste venu d'ailleurs ne s'applique ni vide, ni au milieu d'un geste ouvert.**
#[test]
fn test_jrn_un_geste_d_ailleurs_attend_et_n_est_jamais_vide() {
    let mut store = Store::new("t");
    assert!(!store.appliquer_comme_un_geste(Transaction { edits: vec![] }));
    let pose = || Transaction {
        edits: vec![Edit::Image {
            board: "main".into(),
            slot: Slot::inserted(0, photo("A")),
        }],
    };
    store.begin_live_edit();
    assert!(!store.appliquer_comme_un_geste(pose()));
    assert!(store.project.boards[0].images.is_empty());
    store.end_live_edit();
    assert!(store.appliquer_comme_un_geste(pose()));
    assert_eq!(store.project.boards[0].images.len(), 1);
}

/// **Le domaine regardé le reste tant qu'il est au catalogue**, et se lâche quand Ctrl+Z l'en ôte.
#[test]
fn test_nav_le_domaine_regarde_suit_le_catalogue() {
    let mut store = Store::new("t");
    let domaine = Domain {
        id: "d1".into(),
        name: "Eau".into(),
        color: "#60a5fa".into(),
        icon: String::new(),
        defini_a: 0,
    };
    store.try_add_domain(domaine).expect("catalogue vide");
    store.add_annotation("main", texte("T"));
    store.set_domaine_regarde(Some("d1".into()));
    assert!(store.undo(), "défait le texte, pas le domaine");
    assert_eq!(store.domaine_regarde.as_deref(), Some("d1"));
    assert!(store.undo(), "défait le domaine");
    assert_eq!(store.domaine_regarde, None);
}
