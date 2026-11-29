//! ALIGNER par les vraies touches (fiche 223) : `Ctrl+Gauche` aligne deux textes choisis, la
//! palette ne l'offre qu'avec quelque chose à aligner, `Ctrl+Z` le défait.

use crate::app::GlucoseApp;
use crate::commandes::{Commande, Sens};
use glucose_core::types::Annotation;
use winit::event::ElementState;
use winit::keyboard::{Key, ModifiersState, NamedKey};

fn texte(id: &str, x: f64, y: f64) -> Annotation {
    let mut t = Annotation::text(id, x, y, id);
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(100.0), Some(40.0));
    }
    t
}

fn x_de(app: &GlucoseApp, id: &str) -> f64 {
    let b = app.store.active_board().expect("un tableau");
    b.annotations.iter().find(|a| a.id() == id).expect(id).x()
}

#[test]
fn aligner_ctrl_gauche_aligne_et_ctrl_z_defait() {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let tableau = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.store.add_annotation(&tableau, texte("a", 300.0, 10.0));
    app.store.add_annotation(&tableau, texte("b", 120.0, 90.0));
    app.store.clear_selection();
    assert!(
        !app.s_applique(Commande::Aligner(Sens::Gauche)),
        "rien de choisi"
    );
    app.store.select_annotation("a".into(), true);
    app.store.select_annotation("b".into(), true);
    assert!(app.s_applique(Commande::Aligner(Sens::Gauche)));
    app.modifiers = ModifiersState::CONTROL;
    app.handle_shortcut_input(&Key::Named(NamedKey::ArrowLeft), ElementState::Pressed);
    app.modifiers = ModifiersState::empty();
    assert_eq!((x_de(&app, "a"), x_de(&app, "b")), (120.0, 120.0));
    assert!(
        !app.s_applique(Commande::Aligner(Sens::Gauche)),
        "déjà aligné"
    );
    assert!(app.executer(Commande::Annuler));
    assert_eq!(x_de(&app, "a"), 300.0, "un seul geste");
}

/// **`Ctrl+Maj+Droite` distribue en ligne, à l'écart du tiroir Ordonner** (fiche 224) : la main
/// règle l'écart là, la distribution le prend.
#[test]
fn distribuer_ctrl_maj_droite_a_l_ecart_du_tiroir() {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let tableau = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.store.add_annotation(&tableau, texte("a", 300.0, 10.0));
    app.store.add_annotation(&tableau, texte("b", 100.0, 90.0));
    app.store.clear_selection();
    app.store.select_annotation("a".into(), true);
    app.store.select_annotation("b".into(), true);
    app.dock_manager.organize.gap = 30.0;
    assert!(app.s_applique(Commande::Distribuer(glucose_core::store::Rangee::Ligne)));
    app.modifiers = ModifiersState::CONTROL | ModifiersState::SHIFT;
    app.handle_shortcut_input(&Key::Named(NamedKey::ArrowRight), ElementState::Pressed);
    app.modifiers = ModifiersState::empty();
    assert_eq!((x_de(&app, "b"), x_de(&app, "a")), (100.0, 230.0));
    assert!(!app.s_applique(Commande::Distribuer(glucose_core::store::Rangee::Ligne)));
    app.dock_manager.organize.gap = 16.0;
    assert!(
        app.s_applique(Commande::Distribuer(glucose_core::store::Rangee::Ligne)),
        "un autre écart, une autre ligne"
    );
}
