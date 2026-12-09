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
