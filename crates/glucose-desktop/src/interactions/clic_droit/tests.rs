use crate::app::GlucoseApp;
use glucose_core::types::{Annotation, BoardImage};
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

const ICI: (f64, f64) = (400.0, 300.0);
const LA: (f64, f64) = (800.0, 500.0);

fn deux_images() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    for (id, (x, y)) in [("ici", ICI), ("la", LA)] {
        let vp = app.store.viewport();
        let (wx, wy) = crate::canvas::screen_to_world(x, y, &vp);
        app.store.add_image(
            &board,
            BoardImage::new(id.to_string(), wx - 40.0, wy - 40.0, 100.0, 100.0),
        );
    }
    app.store.clear_selection();
    app
}

fn clic_droit(app: &mut GlucoseApp, (x, y): (f64, f64)) {
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
    app.handle_mouse_down(MouseButton::Right, 1440.0, 900.0);
    app.handle_mouse_up(MouseButton::Right);
}

fn choisies(app: &GlucoseApp) -> Vec<String> {
    let mut v: Vec<String> = app.store.selected_image_ids.iter().cloned().collect();
    v.sort();
    v
}

#[test]
fn test_37_le_clic_droit_choisit_le_noeud_vise() {
    let mut app = deux_images();
    clic_droit(&mut app, ICI);
    assert_eq!(choisies(&app), ["ici"]);
    app.ui.context_menu_at = None;
    clic_droit(&mut app, LA);
    assert_eq!(choisies(&app), ["la"], "un autre nœud prend la place");
}

#[test]
fn test_37_un_membre_de_la_selection_la_garde_et_le_vide_aussi() {
    let mut app = deux_images();
    app.store
        .set_selected_image_ids(vec!["ici".into(), "la".into()]);
    clic_droit(&mut app, ICI);
    assert_eq!(choisies(&app), ["ici", "la"]);
    app.ui.context_menu_at = None;
    clic_droit(&mut app, (200.0, 700.0));
    assert_eq!(choisies(&app), ["ici", "la"]);
}

#[test]
fn test_37_l_interieur_d_une_membrane_reste_du_vide() {
    let mut app = deux_images();
    let board = app.store.project.active_board_id.clone();
    let vp = app.store.viewport();
    let (wx, wy) = crate::canvas::screen_to_world(100.0, 500.0, &vp);
    app.store
        .add_annotation(&board, Annotation::membrane("m", wx, wy, 400.0, 300.0));
    app.store.clear_selection();
    app.store.set_selected_image_ids(vec!["la".into()]);
    clic_droit(&mut app, (250.0, 620.0));
    assert_eq!(choisies(&app), ["la"]);
    assert!(app.store.selected_annotation_ids.is_empty());
}

#[test]
fn test_37_sous_la_bande_du_haut_rien_ne_se_choisit() {
    let mut app = deux_images();
    let board = app.store.project.active_board_id.clone();
    let vp = app.store.viewport();
    let (wx, wy) = crate::canvas::screen_to_world(600.0, 20.0, &vp);
    app.store.add_image(
        &board,
        BoardImage::new("cachee".to_string(), wx - 40.0, wy - 40.0, 100.0, 100.0),
    );
    app.store.clear_selection();
    app.store.set_selected_image_ids(vec!["la".into()]);
    clic_droit(&mut app, (600.0, 20.0));
    assert_eq!(choisies(&app), ["la"]);
}
