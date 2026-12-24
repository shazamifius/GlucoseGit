//! Les épreuves du singe : ce que la sélection oublie, les piles, les gestes de mise en page, et la
//! navigation après un pas.

use super::*;
use crate::store::journal::{Edit, Slot, Transaction};
use crate::types::{Annotation, BoardImage, CanvasFolder};

fn retire_image(id: &str) -> Edit {
    Edit::Image {
        board: "main".into(),
        slot: Slot::removed(0, BoardImage::new(id, 0.0, 0.0, 1.0, 1.0)),
    }
}

fn pose_image(id: &str) -> Edit {
    Edit::Image {
        board: "main".into(),
        slot: Slot::inserted(0, BoardImage::new(id, 0.0, 0.0, 1.0, 1.0)),
    }
}

fn geste(edits: Vec<Edit>) -> Transaction {
    let mut t = Transaction::default();
    for e in edits {
        t.push(e);
    }
    t
}

#[test]
fn test_la_selection_oublie_ce_qu_un_geste_retire_de_chaque_sorte() {
    let mut s = Store::new("u");
    s.set_selected_image_ids(vec!["i".into(), "i2".into()]);
    s.set_selected_annotation_ids(vec!["a".into(), "a2".into()]);
    s.selected_folder_ids = vec!["f".to_string(), "f2".to_string()].into();
    let t = geste(vec![
        retire_image("i"),
        Edit::Annotation {
            board: "main".into(),
            slot: Slot::removed(0, Annotation::text("a", 0.0, 0.0, "a")),
        },
        Edit::Folder {
            board: "main".into(),
            slot: Slot::removed(0, CanvasFolder::new("f", "f", "")),
        },
    ]);
    oublier_les_retires(&mut s, &t);
    assert_eq!(s.selected_image_ids, ["i2"]);
    assert_eq!(s.selected_annotation_ids, ["a2"]);
    assert_eq!(s.selected_folder_ids, ["f2"]);
}

#[test]
fn test_un_noeud_retire_puis_remis_reste_choisi() {
    let mut s = Store::new("u");
    s.set_selected_image_ids(vec!["i".into(), "j".into()]);
    oublier_les_retires(&mut s, &geste(vec![retire_image("i"), pose_image("i")]));
    assert_eq!(s.selected_image_ids, ["i", "j"]);
    // Posé puis retiré : le résultat net est un retrait.
    oublier_les_retires(&mut s, &geste(vec![pose_image("j"), retire_image("j")]));
    assert_eq!(s.selected_image_ids, ["i"]);
    // Un geste qui ne retire rien ne touche pas à la sélection.
    oublier_les_retires(&mut s, &geste(vec![pose_image("z")]));
    assert_eq!(s.selected_image_ids, ["i"]);
}

#[test]
fn test_les_piles_se_comptent_et_se_disent() {
    let mut s = Store::new("u");
    assert!(!s.can_undo() && !s.can_redo());
    for id in ["a", "b"] {
        s.add_annotation("main", Annotation::text(id, 0.0, 0.0, id));
    }
    assert_eq!((s.undo_depth(), s.redo_depth()), (2, 0));
    assert!(s.can_undo() && !s.can_redo());
    assert!(s.undo());
    assert!(s.undo());
    assert!(!s.undo(), "plus rien à défaire");
    assert_eq!((s.undo_depth(), s.redo_depth()), (0, 2));
    assert!(!s.can_undo() && s.can_redo());
    assert!(s.redo());
    assert_eq!((s.undo_depth(), s.redo_depth()), (1, 1));
}

#[test]
fn test_un_geste_de_mise_en_page_se_defait_qu_il_bouge_ou_qu_il_ajoute() {
    let mut s = Store::new("u");
    s.add_image("main", BoardImage::new("p", 0.0, 0.0, 10.0, 10.0));
    s.add_image("main", BoardImage::new("q", 5.0, 5.0, 10.0, 10.0));
    let xs = |s: &Store| -> Vec<(String, f64)> {
        s.project.boards[0]
            .images
            .iter()
            .map(|i| (i.id.clone(), i.x))
            .collect()
    };
    let depart = xs(&s);
    // Il en bouge une seule : le défaire la rend, et laisse l'autre où elle est.
    let avant = s.undo_depth();
    s.mutate_board_layout("main", |b| b.images[0].x = 99.0);
    assert_eq!(s.undo_depth(), avant + 1);
    assert_eq!(xs(&s), [("p".to_string(), 99.0), ("q".to_string(), 5.0)]);
    assert!(s.undo());
    assert_eq!(xs(&s), depart);
    assert!(s.redo());
    assert_eq!(xs(&s)[0].1, 99.0);
    assert!(s.undo());
    // Il en ajoute une : le défaire la retire, le refaire la rend.
    s.mutate_board_layout("main", |b| {
        b.images.push(BoardImage::new("r", 7.0, 7.0, 10.0, 10.0));
    });
    assert_eq!(s.project.boards[0].images.len(), 3);
    assert!(s.undo());
    assert_eq!(xs(&s), depart);
    assert!(s.redo());
    assert_eq!(s.project.boards[0].images.len(), 3);
    // Un tableau inconnu ne change rien.
    let profondeur = s.undo_depth();
    s.mutate_board_layout("zzz", |b| b.images.clear());
    assert_eq!(s.undo_depth(), profondeur);
}

/// **Un document abîmé, où deux nœuds portent le même nom** (🐞 283) : seul, il se restaure par le chemin ; dans un canevas
/// partagé, rien ne bouge, et le chemin ne part pas.
#[test]
fn difference_283_un_document_abime_ne_dit_pas_son_chemin() {
    for partage in [false, true] {
        let mut s = Store::new("u");
        for x in [1.0, 2.0] {
            let image = BoardImage::new("p", x, 0.0, 10.0, 10.0);
            s.project.boards[0].images.push(image);
        }
        if partage {
            assert!(s.partager_ce_canevas("a7"));
        }
        let avant = s.project.clone();
        let retire = geste(vec![Edit::Image {
            board: "main".into(),
            slot: Slot::removed(0, BoardImage::new("p", 1.0, 0.0, 10.0, 10.0)),
        }]);
        assert_eq!(s.appliquer_comme_un_geste(retire), !partage);
        assert_eq!(s.project == avant, partage, "partagé : {partage}");
        assert_eq!(s.project.boards[0].images.last().map(|i| i.x), Some(2.0));
    }
}

#[test]
fn test_un_geste_venu_d_ailleurs_s_applique_entier_ou_pas_du_tout() {
    let mut s = Store::new("u");
    s.add_image("main", BoardImage::new("p", 0.0, 0.0, 10.0, 10.0));
    let avant = s.undo_depth();
    assert!(!s.appliquer_comme_un_geste(Transaction::default()), "vide");
    assert_eq!(s.undo_depth(), avant);
    // Pendant un geste ouvert, il attend.
    s.begin_live_edit();
    assert!(!s.appliquer_comme_un_geste(geste(vec![pose_image("n")])));
    s.end_live_edit();
    assert_eq!(s.project.boards[0].images.len(), 1);
    // Une édition qui ne s'applique pas : rien ne bouge.
    let impossible = geste(vec![Edit::Image {
        board: "main".into(),
        slot: Slot::removed(7, BoardImage::new("fantome", 0.0, 0.0, 1.0, 1.0)),
    }]);
    assert!(!s.appliquer_comme_un_geste(impossible));
    assert_eq!(s.project.boards[0].images.len(), 1);
    // Un geste valide : un seul pas d'histoire, et la sélection oublie ce qu'il retire.
    s.set_selected_image_ids(vec!["p".into()]);
    let retire = geste(vec![Edit::Image {
        board: "main".into(),
        slot: Slot::removed(0, BoardImage::new("p", 0.0, 0.0, 10.0, 10.0)),
    }]);
    assert!(s.appliquer_comme_un_geste(retire));
    assert_eq!(s.undo_depth(), avant + 1);
    assert!(s.project.boards[0].images.is_empty());
    assert!(s.selected_image_ids.is_empty());
}

#[test]
fn test_apres_un_pas_la_navigation_ne_pointe_pas_dans_le_vide() {
    let mut s = Store::new("u");
    s.create_folder("main", CanvasFolder::new("d", "d", ""));
    let dossier = s.project.boards[0].folders[0].id.clone();
    s.try_enter_folder(&dossier).expect("on entre");
    let dedans = s.project.active_board_id.clone();
    assert_ne!(dedans, "main");
    assert_eq!(s.folder_stack.len(), 1);
    // Défaire la création du dossier où l'on est : le tableau actif disparaît.
    assert!(s.undo());
    assert_eq!(s.project.active_board_id, "main");
    assert!(s.folder_stack.is_empty());
    // Un tableau actif qui existe reste le sien.
    s.settle_navigation();
    assert_eq!(s.project.active_board_id, "main");
    // Le domaine regardé : gardé s'il existe au catalogue, oublié sinon.
    let d = crate::types::Domain {
        id: "eau@1".into(),
        name: "eau".into(),
        color: "#00f".into(),
        icon: String::new(),
        defini_a: 0,
    };
    s.try_add_domain(d).expect("domaine");
    s.domaine_regarde = Some("eau@1".into());
    s.settle_navigation();
    assert_eq!(s.domaine_regarde.as_deref(), Some("eau@1"));
    s.domaine_regarde = Some("disparu".into());
    s.settle_navigation();
    assert_eq!(s.domaine_regarde, None);
    // Et un second tableau actif inexistant revient au premier.
    s.project.active_board_id = "zzz".into();
    s.settle_navigation();
    assert_eq!(s.project.active_board_id, "main");
}

#[test]
fn test_un_geste_de_mise_en_page_defait_aussi_les_annotations_qu_il_bouge() {
    let mut s = Store::new("u");
    s.add_annotation("main", Annotation::text("t1", 0.0, 0.0, "un"));
    s.add_annotation("main", Annotation::text("t2", 50.0, 50.0, "deux"));
    let places = |s: &Store| -> Vec<(f64, f64)> {
        s.project.boards[0]
            .annotations
            .iter()
            .map(|a| {
                let r = a.rect().unwrap();
                (r.left, r.top)
            })
            .collect()
    };
    let depart = places(&s);
    s.mutate_board_layout("main", |b| b.annotations[0].translate(30.0, 40.0));
    let apres = places(&s);
    assert_eq!(apres[0], (depart[0].0 + 30.0, depart[0].1 + 40.0));
    assert_eq!(apres[1], depart[1]);
    assert!(s.undo());
    assert_eq!(places(&s), depart);
    assert!(s.redo());
    assert_eq!(places(&s), apres);
}
