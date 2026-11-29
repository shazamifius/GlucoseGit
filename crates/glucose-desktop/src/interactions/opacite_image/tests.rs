//! L'opacité d'une image au glisser (fiche 216), par les vrais événements de la souris.

use crate::app::GlucoseApp;
use crate::canvas::world_to_screen;
use glucose_core::types::BoardImage;
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;
use winit::keyboard::ModifiersState;

const ECRAN: (f32, f32) = (1440.0, 900.0);
const TROIS: ModifiersState = ModifiersState::CONTROL
    .union(ModifiersState::ALT)
    .union(ModifiersState::SHIFT);

/// Deux images de 200 unités de large, à l'échelle 2 : 400 pixels à l'écran chacune.
fn deux_images(opacite_b: u8) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.viewport = glucose_core::types::Viewport {
            x: 100.0,
            y: 100.0,
            scale: 2.0,
        };
    }
    app.store
        .add_image(&board, BoardImage::new("a", 100.0, 100.0, 200.0, 100.0));
    let mut b = BoardImage::new("b", 400.0, 100.0, 200.0, 100.0);
    b.opacite = opacite_b;
    app.store.add_image(&board, b);
    app.store.clear_selection();
    crate::interactions::resize::tests::render_frame(&mut app);
    app
}

fn opacites(app: &GlucoseApp) -> [u8; 2] {
    let board = app.store.project.active_board_id.clone();
    ["a", "b"].map(|id| app.store.image(&board, id).expect("l'image").opacite)
}

/// Appuie au centre de l'image `id`, les modificateurs `m` tenus.
fn appuyer_sur(app: &mut GlucoseApp, id: &str, m: ModifiersState) {
    let board = app.store.project.active_board_id.clone();
    let r = app.store.image(&board, id).expect("l'image").rect();
    let (sx, sy) = world_to_screen(
        r.left + r.width / 2.0,
        r.top + r.height / 2.0,
        &app.store.viewport(),
    );
    app.modifiers = m;
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
}

/// Glisse de `dx` pixels de l'écran, en quatre pas.
fn glisser(app: &mut GlucoseApp, dx: f64) {
    let (x0, y0) = app.mouse_pos;
    for i in 1..=4 {
        app.handle_cursor_moved(PhysicalPosition::new(x0 + dx * f64::from(i) / 4.0, y0));
    }
}

/// **`Ctrl+Alt+Maj` + glisser sur une image** : vers la gauche d'un quart de sa largeur à
/// l'écran, un quart d'opacité en moins — l'image seule, choisie par l'appui, l'autre ne bouge
/// pas ; un seul `Ctrl+Z` défait le geste, et l'image n'a pas bougé de place.
#[test]
fn opacite_216_le_glisser_sur_une_image() {
    let mut app = deux_images(255);
    let board = app.store.project.active_board_id.clone();
    let avant = app.store.image(&board, "a").expect("a").rect();
    appuyer_sur(&mut app, "a", TROIS);
    glisser(&mut app, -100.0);
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(opacites(&app), [191, 255], "0,75 × 255 = 191,25");
    assert_eq!(
        app.store.selected_image_ids.to_vec(),
        ["a"],
        "l'appui l'a choisie"
    );
    assert_eq!(
        app.store.image(&board, "a").expect("a").rect(),
        avant,
        "rien n'a bougé de place"
    );
    app.store.undo();
    assert_eq!(opacites(&app), [255, 255], "un Ctrl+Z défait le geste");
}

/// **Toute la sélection, chacune depuis la sienne** : la largeur entière vers la droite les rend
/// opaques ; deux largeurs vers la gauche les mènent à l'estompe, jamais en dessous ; `Échap`
/// rend leurs opacités de départ, sans rien laisser à défaire.
#[test]
fn opacite_216_la_selection_entiere_et_echap() {
    let mut app = deux_images(128);
    app.store
        .set_selected_image_ids(vec!["a".to_string(), "b".to_string()]);
    let profondeur = app.store.undo_depth();
    appuyer_sur(&mut app, "a", TROIS);
    glisser(&mut app, 400.0);
    assert_eq!(
        opacites(&app),
        [255, 255],
        "opaques, la plus transparente comprise"
    );
    glisser(&mut app, -1200.0);
    assert_eq!(
        opacites(&app),
        [BoardImage::OPACITE_MINIMALE; 2],
        "jamais cachées"
    );
    app.escape_gesture();
    assert_eq!(
        opacites(&app),
        [255, 128],
        "Échap rend les opacités du départ"
    );
    assert!(app.glisser.opacite.is_none());
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(app.store.undo_depth(), profondeur, "rien à défaire");
}

/// **Sans les trois touches, rien ne change d'opacité** : `Ctrl+Alt` seuls, la main glisse
/// l'image comme d'habitude.
#[test]
fn opacite_216_sans_les_trois_touches_le_glisser_reste_un_glisser() {
    let mut app = deux_images(255);
    appuyer_sur(&mut app, "a", ModifiersState::CONTROL | ModifiersState::ALT);
    glisser(&mut app, -100.0);
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(opacites(&app), [255, 255]);
    assert!(app.glisser.opacite.is_none());
}
