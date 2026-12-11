//! 🐞 64 (CHOIX-2, fiche 294) : la sélection se défait au clavier, et `Ctrl+Z` la rend.

use super::*;
use glucose_core::types::BoardImage;
use winit::event::ElementState;
use winit::keyboard::{Key, ModifiersState, SmolStr};

/// Deux images, rien de choisi, la main levée.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    for k in 0..2 {
        app.store.add_image(
            &board,
            BoardImage::new(format!("i{k}"), 0.0, 0.0, 10.0, 10.0),
        );
    }
    app.store.clear_selection();
    app.store.noter_les_choix(false);
    app
}

fn choisir(app: &mut GlucoseApp, id: &str) {
    app.store.select_image(id.into(), false);
    app.store.noter_les_choix(false);
}

fn ctrl(app: &mut GlucoseApp, lettre: &str) {
    app.modifiers = ModifiersState::CONTROL;
    app.handle_shortcut_input(&Key::Character(SmolStr::new(lettre)), ElementState::Pressed);
}

/// **🐞 105 : après une ouverture, la pile du document est vide** — et `Ctrl+Z` doit encore rendre
/// la sélection d'avant : la commande ne regardait que la pile, et ne s'appliquait pas.
#[test]
fn ctrl_z_rend_la_selection_meme_quand_la_pile_du_document_est_vide() {
    let mut app = app();
    app.store.journal.clear();
    app.store.noter_les_choix(false);
    choisir(&mut app, "i0");
    choisir(&mut app, "i1");
    assert!(!app.store.can_undo(), "rien à défaire dans le document");
    ctrl(&mut app, "z");
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i0"]);
    ctrl(&mut app, "y");
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i1"]);
}

#[test]
fn echap_lache_la_selection_et_ctrl_z_la_rend() {
    let mut app = app();
    choisir(&mut app, "i0");
    app.escape_gesture();
    app.store.noter_les_choix(false);
    assert_eq!(app.store.compte_de_la_selection(), 0, "Échap lâche tout");
    ctrl(&mut app, "z");
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i0"]);
}

#[test]
fn ctrl_z_revient_a_la_selection_d_avant_puis_ctrl_y_la_refait() {
    let mut app = app();
    choisir(&mut app, "i0");
    choisir(&mut app, "i1");
    ctrl(&mut app, "z");
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i0"]);
    app.retablir();
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i1"]);
}
