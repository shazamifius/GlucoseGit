//! 🐞 128 — tourner sans touche, par la bande juste hors d'un coin ; par le vrai chemin de la souris.

use super::*;
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;
use winit::keyboard::ModifiersState;

const ECRAN: (f32, f32) = (1440.0, 900.0);
/// Le centre du monde, à l'écran.
const ORIGINE: (f64, f64) = (720.0, 450.0);
/// Une image de 400 × 200, centrée à l'origine : son coin bas-droit est en (200, 100).
const COIN: (f64, f64) = (200.0, 100.0);

/// L'image seule et choisie, vue au `zoom`.
fn app_au_zoom(zoom: f64) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    if let Some(board) = app.store.active_board_mut() {
        board.annotations.clear();
        board.images.clear();
        (board.viewport.x, board.viewport.y, board.viewport.scale) = (ORIGINE.0, ORIGINE.1, zoom);
    }
    let image = glucose_core::types::BoardImage::new("img", 0.0, 0.0, 400.0, 200.0);
    app.store.add_image(&b, image);
    app.store.select_image("img".into(), false);
    app.renderer.sync_spatial_index(&app.store);
    app
}

/// Le point à `px` pixels d'écran hors du coin bas-droit, sur sa diagonale.
fn hors_du_coin(zoom: f64, px: f64) -> (f64, f64) {
    let d = px / std::f64::consts::SQRT_2;
    (ORIGINE.0 + COIN.0 * zoom + d, ORIGINE.1 + COIN.1 * zoom + d)
}

fn image(app: &GlucoseApp) -> (f64, f64, f64) {
    let i = app.store.active_board().and_then(|b| b.images.first());
    let i = i.expect("l'image");
    (i.rotation, i.width, i.height)
}

/// Appuie en `depart`, mène la main vers le bas-gauche, lâche.
fn tirer(app: &mut GlucoseApp, depart: (f64, f64)) {
    app.handle_cursor_moved(PhysicalPosition::new(depart.0, depart.1));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
    for pas in 1..=4 {
        let k = f64::from(pas) * 60.0;
        app.handle_cursor_moved(PhysicalPosition::new(depart.0 - k, depart.1 + k / 3.0));
    }
    app.handle_mouse_up(MouseButton::Left);
}

/// **Juste hors d'un coin, sans touche, l'image tourne et garde sa taille** — à deux zooms que
/// quatre fois séparent : la bande se mesure en pixels d'écran, comme la poignée.
#[test]
fn bug_128_hors_du_coin_sans_touche_l_image_tourne() {
    for zoom in [0.5, 2.0] {
        let mut app = app_au_zoom(zoom);
        tirer(&mut app, hors_du_coin(zoom, 40.0));
        let (angle, w, h) = image(&app);
        assert!(angle.abs() > 0.1, "au zoom {zoom}, l'image n'a pas tourné");
        assert_eq!((w, h), (400.0, 200.0), "au zoom {zoom}, sa taille a changé");
        assert!(
            app.store.selected_image_ids.contains("img"),
            "toujours choisie"
        );
    }
}

/// **En mode référence aussi** — là où `Alt` + glisser déplace la fenêtre : la bande, sans
/// touche, n'a rien à lui disputer.
#[test]
fn bug_128_en_mode_reference_la_bande_tourne() {
    let mut app = app_au_zoom(1.0);
    app.basculer_le_mode_reference();
    assert!(app.ui.en_reference());
    tirer(&mut app, hors_du_coin(1.0, 40.0));
    assert!(
        image(&app).0.abs() > 0.1,
        "en mode référence, l'image n'a pas tourné"
    );
}

/// **Plus loin que la bande, le vide** : un clic y désélectionne, comme avant.
#[test]
fn bug_128_plus_loin_que_la_bande_le_clic_deselectionne() {
    let mut app = app_au_zoom(1.0);
    let (x, y) = hors_du_coin(1.0, 80.0);
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_mouse_up(MouseButton::Left);
    assert!(
        app.store.selected_image_ids.is_empty(),
        "le vide désélectionne"
    );
    assert_eq!(image(&app).0, 0.0);
}

/// **Sur le coin, la taille ; `Alt` sur le coin, la rotation** — rien ne change de ce qui marchait.
#[test]
fn bug_128_le_coin_garde_ses_sens() {
    let mut app = app_au_zoom(1.0);
    tirer(&mut app, hors_du_coin(1.0, 0.0));
    let (angle, w, _) = image(&app);
    assert_eq!(angle, 0.0, "le coin ne tourne pas");
    assert_ne!(w, 400.0, "le coin change la taille");

    let mut app = app_au_zoom(1.0);
    app.modifiers = ModifiersState::ALT;
    tirer(&mut app, hors_du_coin(1.0, 0.0));
    assert!(image(&app).0.abs() > 0.1, "Alt + coin tourne toujours");
}

/// **Le curseur annonce la rotation dans la bande, et seulement là.**
#[test]
fn bug_128_la_bande_se_survole_en_tournant() {
    let mut app = app_au_zoom(1.0);
    let survoler = |app: &mut GlucoseApp, px: f64| {
        let (x, y) = hors_du_coin(1.0, px);
        app.handle_cursor_moved(PhysicalPosition::new(x, y));
        app.coin_qui_tourne()
    };
    assert_eq!(
        survoler(&mut app, 40.0),
        Some(Handle::BottomRight),
        "la bande"
    );
    assert_eq!(survoler(&mut app, 0.0), None, "le coin : la taille");
    assert_eq!(survoler(&mut app, 80.0), None, "le vide");
    assert_eq!(survoler(&mut app, -40.0), None, "dedans : l'image");
}

/// **La flèche courbe se voit** : de l'encre noire bordée de blanc, et des coins transparents.
#[test]
fn bug_128_la_fleche_courbe_est_dessinee() {
    let rgba = fleche_courbe();
    assert_eq!(rgba.len(), usize::from(COTE) * usize::from(COTE) * 4);
    let px = |x: usize, y: usize| &rgba[(y * usize::from(COTE) + x) * 4..][..4];
    assert_eq!(px(0, 0)[3], 0, "un coin transparent");
    let noirs = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| **p == [0, 0, 0, 255])
        .count();
    let blancs = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| **p == [255, 255, 255, 255])
        .count();
    assert!(noirs > 40 && blancs > 40, "{noirs} noirs, {blancs} blancs");
}

/// **Un groupe aussi** : deux images choisies, la bande hors du coin de leur cadre les tourne.
#[test]
fn bug_128_la_bande_tourne_un_groupe() {
    let mut app = app_au_zoom(1.0);
    let b = app.store.project.active_board_id.clone();
    let autre = glucose_core::types::BoardImage::new("autre", -100.0, -50.0, 200.0, 100.0);
    app.store.add_image(&b, autre);
    app.store
        .set_selected_image_ids(vec!["img".into(), "autre".into()]);
    app.renderer.sync_spatial_index(&app.store);
    // Le cadre du groupe est celui de « img » : « autre » tient dans son quart haut-gauche.
    tirer(&mut app, hors_du_coin(1.0, 40.0));
    assert!(image(&app).0.abs() > 0.1, "le groupe n'a pas tourné");
}

/// **Au doigt, rien ne change** (sa demande pour le téléphone) : le doigt qui part juste hors du
/// coin déplace le canevas, comme avant ; l'image ne tourne pas.
#[test]
fn bug_128_au_doigt_la_bande_n_existe_pas() {
    let mut app = app_au_zoom(1.0);
    let depart = hors_du_coin(1.0, 40.0);
    let doigt = |app: &mut GlucoseApp, phase, (x, y): (f64, f64)| {
        app.toucher(&winit::event::Touch {
            device_id: winit::event::DeviceId::dummy(),
            phase,
            location: PhysicalPosition::new(x, y),
            force: None,
            id: 1,
        });
    };
    doigt(&mut app, winit::event::TouchPhase::Started, depart);
    for pas in 1..=4 {
        let k = f64::from(pas) * 60.0;
        let ici = (depart.0 - k, depart.1 + k / 3.0);
        doigt(&mut app, winit::event::TouchPhase::Moved, ici);
    }
    doigt(
        &mut app,
        winit::event::TouchPhase::Ended,
        (depart.0 - 240.0, depart.1 + 80.0),
    );
    let (angle, w, h) = image(&app);
    assert_eq!(
        (angle, w, h),
        (0.0, 400.0, 200.0),
        "au doigt, l'image ne tourne pas"
    );
}
