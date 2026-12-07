//! Le mode d'une membrane (fiche 278).

use super::*;

fn avec_une_membrane() -> Store {
    let mut store = Store::new("P");
    let tableau = store.project.active_board_id.clone();
    store.add_annotation(&tableau, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    store
}

/// **Classique devient étirée, étirée devient minimisée, et jamais classique ; `Ctrl+Z` rend le mode
/// d'avant, `Ctrl+Maj+Z` le remet.**
#[test]
fn mode_1_changer_le_mode_d_une_membrane() {
    let mut store = avec_une_membrane();
    assert_eq!(store.mode_de("m"), Some(MembraneMode::Classic));
    store
        .changer_le_mode("m", MembraneMode::Stretched)
        .expect("étirée");
    assert_eq!(store.mode_de("m"), Some(MembraneMode::Stretched));
    store
        .changer_le_mode("m", MembraneMode::Minimized)
        .expect("minimisée");
    assert_eq!(store.mode_de("m"), Some(MembraneMode::Minimized));
    assert!(
        store.changer_le_mode("m", MembraneMode::Classic).is_err(),
        "jamais classique"
    );
    assert_eq!(store.mode_de("m"), Some(MembraneMode::Minimized));
    assert!(store.undo());
    assert_eq!(
        store.mode_de("m"),
        Some(MembraneMode::Stretched),
        "un geste"
    );
    assert!(store.redo());
    assert_eq!(store.mode_de("m"), Some(MembraneMode::Minimized));
    assert!(store
        .changer_le_mode("absente", MembraneMode::Stretched)
        .is_err());
    assert_eq!(store.mode_de("absente"), None);
}
