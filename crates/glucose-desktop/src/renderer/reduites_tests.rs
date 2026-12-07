//! Le contenu des membranes minimisées, à leur échelle (fiche 278, tranche 3), par la voie
//! processeur.

use crate::params::{Pointer, SceneOverlay};
use crate::renderer::{Cadrage, Regard, Renderer};
use crate::ui::UiState;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, MembraneMode, Viewport};
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (1440, 900);

/// Une minimisée de 200 × 200 en (100, 200), qui porte une membrane rouge de 800 × 800 à son
/// coin : `k` = 1/4, la rouge la remplit exactement.
fn document(mode: MembraneMode) -> Store {
    let mut store = Store::new("Projet");
    let board = store.project.active_board_id.clone();
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    store.set_viewport(&board, vue);
    let mut m = Annotation::membrane("m", 100.0, 200.0, 200.0, 200.0);
    if let Annotation::Membrane { mode: le_sien, .. } = &mut m {
        *le_sien = mode;
    }
    let mut rouge = Annotation::membrane("rouge", 100.0, 200.0, 800.0, 800.0);
    if let Annotation::Membrane { color, .. } = &mut rouge {
        *color = Some("#ff0000".into());
    }
    rouge.set_membrane_id(Some("m".into()));
    store.add_annotation(&board, m);
    store.add_annotation(&board, rouge);
    store.clear_selection();
    store
}

fn rendre(store: &Store) -> Pixmap {
    let mut image = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
    let guides = glucose_core::smart_align::SnapGuides::default();
    Renderer::new().render(
        &mut image.as_mut(),
        store,
        &mut UiState::new(),
        SceneOverlay::sans_rien(&guides),
        Pointer { x: -1.0, y: -1.0 },
        Regard::immobile(),
    );
    image
}

/// Combien ce pixel penche vers le rouge.
fn rougeur(image: &Pixmap, (x, y): (u32, u32)) -> i32 {
    let p = image.pixel(x, y).expect("dans l'image");
    i32::from(p.red()) - i32::from(p.green())
}

/// **Le cadrage donne au contenu d'une minimisée sa propre vue** : la scène ne le porte plus, la
/// sous-vue le porte, à l'échelle composée, son coin sur celui de la membrane.
#[test]
fn mode_3_le_cadrage_prete_sa_vue_a_la_minimisee() {
    let store = document(MembraneMode::Minimized);
    let mut renderer = Renderer::new();
    let (_, rangs, _) = renderer.cadrer(&store, ECRAN, 0.0, Cadrage::plein());
    // Rang 0 : m ; rang 1 : la rouge.
    assert_eq!(rangs, [0], "la scène ne porte que la minimisée");
    let sv = &renderer.reduites.sous_vues;
    assert_eq!(sv.len(), 1);
    assert_eq!(sv[0].rangs, [1]);
    assert!((sv[0].vp.scale - 0.25).abs() < 1e-12);
    // Ses flèches lisent leurs bouts depuis son contenu, pas depuis le monde.
    let scene = crate::params::ViewPass {
        vp: sv[0].vp,
        visibles: &[],
        index: &renderer.spatial_hash,
        contournement: Some(renderer.contournement()),
        header_h: 0.0,
        densite: 1.0,
    };
    let bouts = super::passe_de(scene, &sv[0])
        .contournement
        .and_then(|c| c.bouts);
    assert_eq!(bouts.map(|b| b.cadre), Some(Some(0)));
    let coin = crate::canvas::world_to_screen(100.0, 200.0, &sv[0].vp);
    assert_eq!(
        coin,
        (100.0, 200.0),
        "le coin du contenu tombe sur celui de la membrane"
    );
}

/// **À l'écran : la rouge tient dans la membrane, et rien n'est resté à sa place vraie.**
/// Classique, la même rouge déborde jusqu'en (900, 1000) ; minimisée, elle remplit la boîte et
/// le dehors reste nu.
#[test]
fn mode_3_le_contenu_d_une_minimisee_tient_dans_sa_boite() {
    let classique = rendre(&document(MembraneMode::Classic));
    let minimisee = rendre(&document(MembraneMode::Minimized));
    let dedans = (200, 300);
    let dehors = (600, 700);
    assert!(
        rougeur(&classique, dehors) > 10,
        "classique, la rouge déborde"
    );
    assert!(
        rougeur(&minimisee, dedans) > 10,
        "minimisée, elle est dans la boîte"
    );
    assert!(
        rougeur(&minimisee, dehors).abs() <= 2,
        "minimisée, le dehors est nu : {}",
        rougeur(&minimisee, dehors)
    );
}

/// La minimisée du clic : 200 × 200 en (100, 200), son contenu jusqu'en (900, 1000) — k = 1/4. La
/// petite, en (500, 600) vraie, se voit en (200, 300), 50 × 50.
fn app_minimisee() -> crate::app::GlucoseApp {
    let mut app = crate::app::GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    let mut m = Annotation::membrane("m", 100.0, 200.0, 200.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    let mut grande = Annotation::membrane("grande", 100.0, 200.0, 800.0, 800.0);
    grande.set_membrane_id(Some("m".into()));
    let mut petite = Annotation::membrane("petite", 500.0, 600.0, 200.0, 200.0);
    petite.set_membrane_id(Some("m".into()));
    for a in [m, grande, petite] {
        app.store.add_annotation(&board, a);
    }
    app
}

/// **Le clic vise ce qu'il voit** : dans la minimisée, une petite membrane de son contenu
/// s'attrape là où elle est dessinée — et plus du tout à sa place vraie, où rien ne se voit.
#[test]
fn mode_3_le_clic_vise_le_contenu_la_ou_il_est_dessine() {
    let mut app = app_minimisee();
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let vise = |app: &crate::app::GlucoseApp, x, y| app.pick_candidate_at(x, y).map(|c| c.id);
    assert_eq!(
        vise(&app, 225.0, 325.0).as_deref(),
        Some("petite"),
        "là où elle se voit"
    );
    assert_eq!(
        vise(&app, 120.0, 220.0).as_deref(),
        Some("grande"),
        "le reste du contenu"
    );
    assert_eq!(
        vise(&app, 600.0, 700.0),
        None,
        "à sa place vraie, rien ne se voit"
    );
    // Une flèche qui en sort part de là où elle se voit.
    use glucose_core::arrow::Noeuds;
    let noeuds = crate::renderer::arrow::NoeudsDuRendu {
        board: app.store.active_board().expect("un tableau"),
        index: Some(&app.renderer.spatial_hash),
        typographie: &app.renderer.typography,
        math: &app.renderer.math,
        contournement: Some(app.renderer.contournement()),
    };
    let vue = glucose_core::geometry::Rect::new(200.0, 300.0, 50.0, 50.0);
    assert_eq!(
        noeuds.boite("petite"),
        Some(vue),
        "le bout d'une flèche sortante"
    );
}

/// **Un nœud d'une minimisée suit la souris** : glissé de 20 pixels d'écran, il se déplace de
/// 80 dans son contenu (k = 1/4), redessine tout l'écran à chaque pas — et reste dans la minimisée.
#[test]
fn mode_3_un_noeud_reduit_suit_la_souris() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    // Une voisine du monde dont le bord tombe à 4 unités de la place vraie d'arrivée : l'aimant,
    // qui regarde le monde, l'y collerait — il n'a rien à faire dans une minimisée.
    let mut voisine = Annotation::text("voisine", 584.0, 560.0, "Voisine");
    if let Annotation::Text { width, height, .. } = &mut voisine {
        (*width, *height) = (Some(100.0), Some(30.0));
    }
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(&board, voisine);
    app.store.clear_selection();
    app.ui.smart_align = true;
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    // La petite est une membrane : un premier clic la choisit, au relâchement ; choisie, elle se
    // glisse par son vide (MEMB-SEL-1).
    app.handle_cursor_moved(PhysicalPosition::new(225.0, 325.0));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_mouse_up(MouseButton::Left);
    app.last_click = None;
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_cursor_moved(PhysicalPosition::new(235.0, 325.0));
    let _ = app.prendre_la_salissure();
    app.handle_cursor_moved(PhysicalPosition::new(245.0, 325.0));
    // Elle se dessine ailleurs que sa boîte vraie : un pas redessine tout, sinon sa trace reste.
    assert_eq!(
        app.prendre_la_salissure(),
        crate::salissure::Salissure::Tout,
        "un pas dans une minimisée"
    );
    app.handle_mouse_up(MouseButton::Left);
    let b = app.store.active_board().expect("un tableau");
    let petite = b.annotation("petite").expect("la petite");
    assert_eq!(
        (petite.x(), petite.y()),
        (580.0, 600.0),
        "20 px d'écran, 80 dans la minimisée"
    );
    assert_eq!(
        petite.membrane_id(),
        Some("m"),
        "elle reste dans la minimisée"
    );
}
