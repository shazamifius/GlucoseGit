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

/// **« Normaliser la hauteur », par la palette** (fiche 226) : deux images à la même hauteur, la
/// moyenne géométrique des leurs, chacune autour de son centre ; un seul geste à défaire, et la
/// palette ne l'offre plus une fois fait.
#[test]
fn normaliser_la_hauteur_par_la_palette() {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let tableau = app.store.project.active_board_id.clone();
    for (id, w, h) in [("a", 300.0, 100.0), ("b", 100.0, 400.0)] {
        let img = glucose_core::types::BoardImage::new(id, 500.0, 500.0, w, h);
        app.store.add_image(&tableau, img);
    }
    app.store.clear_selection();
    app.store.selected_image_ids = vec!["a".to_string(), "b".to_string()].into();
    let normaliser = Commande::de_l_id("normaliser.hauteur").expect("dans la palette");
    let taille = |app: &GlucoseApp, id: &str| {
        let i = app.store.image(&tableau, id).expect("là");
        (i.x, i.width.round(), i.height.round())
    };
    assert!(app.s_applique(normaliser));
    assert!(app.executer(normaliser));
    assert_eq!(taille(&app, "a"), (500.0, 600.0, 200.0));
    assert_eq!(taille(&app, "b"), (500.0, 50.0, 200.0));
    assert!(!app.s_applique(normaliser), "déjà fait");
    assert!(app.executer(Commande::Annuler));
    assert_eq!(taille(&app, "a"), (500.0, 300.0, 100.0), "un seul geste");
    assert_eq!(taille(&app, "b"), (500.0, 100.0, 400.0));
}

/// **🐞 59 — Ordonner glisse** : aligner déplace « a » de 180 vers la gauche ; sa place vraie est
/// tout de suite la neuve, il se voit encore à droite, puis glisse. « b », qui ne bouge pas, ne
/// glisse pas ; un `Ctrl+Z` pose tout d'un coup.
#[test]
fn ordonner_59_ce_qui_est_aligne_glisse() {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let tableau = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.store.add_annotation(&tableau, texte("a", 300.0, 10.0));
    app.store.add_annotation(&tableau, texte("b", 120.0, 90.0));
    app.store.select_annotation("a".into(), true);
    app.store.select_annotation("b".into(), true);
    assert!(app.renderer.glissements.est_vide());
    assert!(app.executer(Commande::Aligner(Sens::Gauche)));
    assert_eq!(x_de(&app, "a"), 120.0, "sa place vraie est la neuve");
    let ms = app.horloge_ms();
    let (dx, dy) = app.renderer.glissements.decalage("a", ms);
    assert!(
        dx > 1.0 && dx <= 180.0 + 1e-6,
        "il se voit encore à droite : {dx}"
    );
    assert_eq!(dy, 0.0);
    assert_eq!(app.renderer.glissements.decalage("b", ms), (0.0, 0.0));
    assert!(app.executer(Commande::Annuler));
    assert!(
        app.renderer.glissements.est_vide(),
        "Ctrl+Z pose tout d'un coup"
    );
}
