//! L'ARBRE par la vraie souris (fiche 235) : la commande ouvre le tiroir, un clic sur une ligne
//! choisit son nœud, un clic ailleurs ne le change pas.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::dock::{arbre, cadre_du_panneau, TabId};
use glucose_core::types::{Annotation, BoardImage};
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

const ECRAN: (f32, f32) = (1440.0, 900.0);

fn appli() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let b = app.store.project.active_board_id.clone();
    if let Some(board) = app.store.active_board_mut() {
        board.images.clear();
        board.annotations.clear();
    }
    app.store
        .add_annotation(&b, Annotation::text("t-haut", 0.0, 0.0, "Premier. Suite."));
    app.store
        .add_image(&b, BoardImage::new("img-1", 5000.0, 5000.0, 100.0, 100.0));
    app.store.clear_selection();
    app
}

fn cliquer_sur_la_ligne(app: &mut GlucoseApp, k: usize) {
    let ecran = app.screen_frame(ECRAN.0, ECRAN.1);
    let cadre = cadre_du_panneau(&app.dock_manager, &app.store, ecran, TabId::Arbre)
        .expect("le tiroir est ouvert");
    let layout = arbre::layout_arbre_panel(cadre, &app.dock_manager.arbre);
    let r = layout.lignes[k];
    app.handle_cursor_moved(PhysicalPosition::new(
        f64::from(r.x + r.w / 2.0),
        f64::from(r.y + r.h / 2.0),
    ));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_mouse_up(MouseButton::Left);
}

#[test]
fn la_commande_ouvre_le_tiroir_et_un_clic_choisit_le_noeud() {
    let mut app = appli();
    assert!(app.s_applique(Commande::Arbre));
    assert!(app.executer(Commande::Arbre));
    assert!(app.dock_manager.is_open(TabId::Arbre));
    let ids: Vec<_> = app
        .dock_manager
        .arbre
        .lignes
        .iter()
        .map(|l| l.id.as_str())
        .collect();
    assert_eq!(ids, ["t-haut", "img-1"], "lu à l'ouverture");

    assert!(!app.vol.en_cours());
    cliquer_sur_la_ligne(&mut app, 1);
    assert!(app.vol.en_cours(), "la vue part vers le nœud");
    assert_eq!(
        app.store.selected_image_ids.iter().collect::<Vec<_>>(),
        ["img-1"]
    );
    assert!(app.store.selected_annotation_ids.is_empty());

    cliquer_sur_la_ligne(&mut app, 0);
    assert_eq!(
        app.store.selected_annotation_ids.iter().collect::<Vec<_>>(),
        ["t-haut"]
    );
    assert!(app.store.selected_image_ids.is_empty(), "un seul nœud");

    // Refermer par la même commande.
    assert!(app.executer(Commande::Arbre));
    assert!(!app.dock_manager.is_open(TabId::Arbre));
}

#[test]
fn le_tiroir_suit_le_document_ouvert() {
    let mut app = appli();
    app.executer(Commande::Arbre);
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, Annotation::text("t-bas", 0.0, 900.0, "Dernier."));
    app.suivre_l_arbre();
    assert_eq!(app.dock_manager.arbre.lignes.len(), 3);
}
