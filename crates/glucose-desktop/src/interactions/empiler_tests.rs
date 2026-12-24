//! EMPILER par la vraie touche : `Ctrl+Maj+Gauche` rassemble en éventail ce que
//! `Ctrl+Maj+Droite` remet côte à côte ; la palette ne l'offre que s'il y a de quoi empiler.

use crate::app::GlucoseApp;
use crate::commandes::{clavier_de_glucose, Commande};
use glucose_core::raccourcis::{Accord, Clavier, Couche};
use glucose_core::store::Rangee;
use glucose_core::types::{Annotation, BoardImage};
use winit::event::ElementState;
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// Deux images choisies : « b » à gauche, « a » à droite, posée la première.
fn deux_images() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let tableau = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    for (id, x, y, l) in [("a", 300.0, 50.0, 100.0), ("b", 50.0, 200.0, 200.0)] {
        app.store
            .add_image(&tableau, BoardImage::new(id, x, y, l, 100.0));
    }
    app.store
        .set_selected_image_ids(vec!["a".to_string(), "b".to_string()]);
    app
}

fn presser(app: &mut GlucoseApp, touche: NamedKey) {
    app.modifiers = ModifiersState::CONTROL | ModifiersState::SHIFT;
    app.handle_shortcut_input(&Key::Named(touche), ElementState::Pressed);
    app.modifiers = ModifiersState::empty();
}

fn centre(app: &GlucoseApp, id: &str) -> (f64, f64) {
    let tableau = &app.store.project.active_board_id;
    let i = app.store.image(tableau, id).expect("là");
    (i.x, i.y)
}

/// À cet endroit, au flottant près.
fn est_a(app: &GlucoseApp, id: &str, (x, y): (f64, f64)) -> bool {
    let (ix, iy) = centre(app, id);
    (ix - x).abs() < 1e-6 && (iy - y).abs() < 1e-6
}

/// **`Ctrl+Maj+Gauche` empile, `Ctrl+Maj+Droite` remet côte à côte**, dans la même suite ; ce que le
/// geste déplace glisse, et chaque `Ctrl+Z` en défait un.
#[test]
fn empiler_ctrl_maj_gauche_et_distribuer_remet_cote_a_cote() {
    let mut app = deux_images();
    app.dock_manager.organize.gap = 16.0;
    assert!(app.s_applique(Commande::Empiler));
    presser(&mut app, NamedKey::ArrowLeft);
    let pas = 1.0 - 0.75_f64.sqrt();
    assert!(est_a(&app, "b", (50.0, 50.0)), "{:?}", centre(&app, "b"));
    let a = (200.0 * pas, 100.0 * pas + 50.0);
    assert!(est_a(&app, "a", a), "{:?}", centre(&app, "a"));
    assert!(!app.renderer.glissements.est_vide(), "l'éventail glisse");
    assert!(!app.s_applique(Commande::Empiler), "déjà fait");
    assert!(app.s_applique(Commande::Distribuer(Rangee::Ligne)));
    presser(&mut app, NamedKey::ArrowRight);
    assert!(est_a(&app, "b", (50.0, 50.0)));
    assert!(est_a(&app, "a", (216.0, 50.0)), "{:?}", centre(&app, "a"));
    assert!(app.executer(Commande::Annuler));
    assert!(est_a(&app, "a", a), "l'éventail revient");
    assert!(app.executer(Commande::Annuler));
    assert!(est_a(&app, "a", (300.0, 50.0)) && est_a(&app, "b", (50.0, 200.0)));
}

/// **Une image seule, même choisie avec un texte, ne s'empile pas** : la palette n'en parle pas.
#[test]
fn empiler_ne_s_offre_pas_pour_une_seule_image() {
    let mut app = deux_images();
    let tableau = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&tableau, Annotation::text("t", 0.0, 600.0, "un texte"));
    app.store.set_selected_image_ids(vec!["a".to_string()]);
    app.store.set_selected_annotation_ids(vec!["t".to_string()]);
    assert!(!app.s_applique(Commande::Empiler));
    assert!(!app.executer(Commande::Empiler));
}

/// **Le même accord dans les deux jeux de raccourcis** : le preset PureRef ne le reprend pas.
#[test]
fn empiler_a_son_accord_dans_les_deux_jeux() {
    let glucose = clavier_de_glucose().0.couches()[0].clone();
    let texte = include_str!("../../assets/presets/pureref/raccourcis.txt");
    let (pureref, erreurs) = Couche::lire("pureref", texte);
    assert!(erreurs.is_empty(), "{erreurs:?}");
    let voulu = Accord::lire("Ctrl+Maj+Gauche").unwrap();
    for couches in [vec![glucose.clone()], vec![glucose, pureref]] {
        let clavier = Clavier::de(couches);
        assert_eq!(clavier.accords_de("empiler"), [voulu]);
        assert_eq!(clavier.commandes(&voulu), ["empiler"]);
    }
}
