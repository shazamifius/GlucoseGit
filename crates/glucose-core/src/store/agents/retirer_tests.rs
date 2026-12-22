//! 🐞 226 — une IA retire un dossier, et sait ce qui n'est pas parti.

use crate::store::Store;
use crate::types::{Annotation, CanvasFolder};

/// **Un dossier part avec ce qu'il contient**, un `Ctrl+Z` rend tout ; un nom absent est dit, un
/// nom répété ne compte qu'une fois.
#[test]
fn bug_226_une_ia_retire_un_dossier_et_un_ctrl_z_le_rend() {
    let mut store = Store::new("retirer");
    let ici = store.project.active_board_id.clone();
    store.create_folder(&ici, CanvasFolder::new("", "Archive", ""));
    let porte = |s: &Store| {
        let b = s.active_board().expect("un tableau");
        (b.folders.first()).map(|f| (f.id.clone(), f.child_board_id.clone()))
    };
    let (dossier, dedans) = porte(&store).expect("un dossier");
    // Loin du dossier qui suit : un dossier créé aspire ce qui tombe sous son emprise.
    store.add_annotation(&dedans, Annotation::text("note", 0.0, 9000.0, "gardée"));
    store.create_folder(&dedans, CanvasFolder::new("", "Dedans", ""));
    let plus_bas = (store.project.boards.iter())
        .find(|b| b.id == dedans)
        .map(|b| b.folders[0].child_board_id.clone())
        .expect("un dossier dans le dossier");
    store.add_annotation(&plus_bas, Annotation::text("au fond", 0.0, 0.0, "gardée"));
    store.add_annotation(&ici, Annotation::text("a", 0.0, 300.0, "un"));

    let fait = store
        .geste_d_agent(|s| s.retirer_pour_un_agent(&ici, &["a", &dossier, "absent", "a"]))
        .expect("retiré");
    assert_eq!(fait.retires, 2, "la note et le dossier");
    assert_eq!(fait.introuvables, ["absent"]);
    assert_eq!(
        fait.avec_les_dossiers, 3,
        "la note, le dossier dedans, sa note"
    );
    assert_eq!(porte(&store), None);
    assert!(!store.project.boards.iter().any(|b| b.id == dedans));

    assert!(store.undo());
    assert_eq!(porte(&store), Some((dossier, dedans.clone())), "un geste");
    assert!(store.project.annotation(&dedans, "note").is_some());
    assert!(store.project.annotation(&ici, "a").is_some());
}
