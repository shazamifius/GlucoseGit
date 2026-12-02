//! L'IMAGE SUIVANTE par les vraies touches (fiche 232) : `Page bas` choisit l'image d'après dans
//! l'ordre d'ajout, `Page haut` celle d'avant ; la palette ne l'offre qu'avec des images.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use glucose_core::types::BoardImage;
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

fn choisie(app: &GlucoseApp) -> Vec<String> {
    app.store.selected_image_ids.iter().cloned().collect()
}

#[test]
fn page_bas_et_page_haut_feuillettent_les_images() {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let tableau = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    assert!(!app.s_applique(Commande::ImageSuivante), "aucune image");
    for (i, id) in ["img-3", "img-1", "img-2"].iter().enumerate() {
        let x = 1000.0 * i as f64;
        app.store
            .add_image(&tableau, BoardImage::new(*id, x, 0.0, 100.0, 100.0));
    }
    app.store.clear_selection();
    assert!(app.s_applique(Commande::ImageSuivante));
    app.handle_shortcut_input(&Key::Named(NamedKey::PageDown), ElementState::Pressed);
    assert_eq!(choisie(&app), ["img-1"], "on entre par la première");
    app.handle_shortcut_input(&Key::Named(NamedKey::PageDown), ElementState::Pressed);
    assert_eq!(choisie(&app), ["img-2"]);
    app.handle_shortcut_input(&Key::Named(NamedKey::PageUp), ElementState::Pressed);
    assert_eq!(choisie(&app), ["img-1"]);
    app.handle_shortcut_input(&Key::Named(NamedKey::PageUp), ElementState::Pressed);
    assert_eq!(choisie(&app), ["img-3"], "au bout, de l'autre bout");
}
