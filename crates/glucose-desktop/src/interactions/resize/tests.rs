//! Le redimensionnement joué sur le **vrai** `GlucoseApp`, par le chemin de la souris.
//!
//! C'est la règle § 7.6 : le noyau a beau savoir redimensionner, il ne vaut rien tant
//! qu'aucun test ne prouve qu'un clic sur une poignée l'atteint. Chaque test part d'un appui
//! là où la poignée est dessinée, déplace le pointeur, relâche, et lit le document, la pile
//! d'undo et le curseur.

use super::*;
use crate::params::{Pointer, SceneOverlay};
use crate::renderer::card::text_card_fit_height;
use glucose_core::types::BoardImage;
use tiny_skia::Pixmap;
use winit::dpi::PhysicalPosition;
use winit::event::{ElementState, MouseButton};
use winit::keyboard::{Key, ModifiersState, NamedKey};

const SCREEN: (f32, f32) = (1440.0, 900.0);

/// Rend une frame : c'est ce qui remplit l'index spatial dont le test de clic dépend.
pub(crate) fn render_frame(app: &mut GlucoseApp) -> Pixmap {
    let mut pixmap = Pixmap::new(SCREEN.0 as u32, SCREEN.1 as u32).expect("pixmap");
    let overlay = SceneOverlay::sans_rien(&app.active_guides);
    app.renderer.render(
        &mut pixmap.as_mut(),
        &app.store,
        &mut app.ui,
        overlay,
        Pointer { x: 0.0, y: 0.0 },
        crate::renderer::Regard::immobile(),
    );

    // C'est le rendu lui-même qui DEMANDE les images, sans jamais les attendre (DECODE-1) :
    // la première passe ne peut que dessiner des cadres. Un témoin doit montrer la photo,
    // alors il attend le chantier et repasse une fois -- ce que l'application ne fait jamais.
    if app.renderer.magasin.en_travail() > 0 {
        app.renderer.magasin.attendre_le_chantier();
        let overlay = SceneOverlay::sans_rien(&app.active_guides);
        app.renderer.render(
            &mut pixmap.as_mut(),
            &app.store,
            &mut app.ui,
            overlay,
            Pointer { x: 0.0, y: 0.0 },
            crate::renderer::Regard::immobile(),
        );
    }
    pixmap
}

pub(super) fn render(app: &mut GlucoseApp) {
    render_frame(app);
}

/// Une application dont la caméra place l'origine au milieu du canevas.
pub(in crate::interactions) fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.viewport.x = 400.0;
        b.viewport.y = 300.0;
    }
    app
}

pub(in crate::interactions) fn with_image(
    app: &mut GlucoseApp,
    id: &str,
    cx: f64,
    cy: f64,
    w: f64,
    h: f64,
) {
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_image(&board, BoardImage::new(id, cx, cy, w, h));
    render(app);
}

pub(in crate::interactions) fn image_box(app: &GlucoseApp, id: &str) -> AlignRect {
    let img = app
        .store
        .active_board()
        .and_then(|b| b.images.iter().find(|i| i.id == id))
        .expect("image");
    img.rect()
}

pub(crate) fn text_card(id: &str, x: f64, y: f64, width: f64, text: &str) -> Annotation {
    Annotation::Text {
        id: id.into(),
        x,
        y,
        width: Some(width),
        height: Some(48.0),
        text: text.into(),
        font_size: Some(14.0),
        color: None,
        cursor_pos: None,
        source_file: None,
        membrane_id: None,
        domains: Vec::new(),
        mirror_of: None,
        temporal_anchor: None,
        reserve: Default::default(),
        libre: false,
    }
}

pub(super) fn ann_box(app: &GlucoseApp, id: &str) -> AlignRect {
    let ann = app
        .store
        .active_board()
        .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
        .expect("annotation");
    ann.rect().expect("boîte")
}

/// Appuie exactement sur `handle` du rectangle monde `rect`.
pub(in crate::interactions) fn press_handle(app: &mut GlucoseApp, rect: AlignRect, handle: Handle) {
    let vp = app.store.viewport();
    let (hx, hy) = handle.position_on(rect);
    let (sx, sy) = vp.vers_l_ecran((hx, hy));
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
}

/// Déplace le pointeur de `(dx, dy)` unités monde, en `steps` événements.
pub(in crate::interactions) fn drag_by(app: &mut GlucoseApp, dx: f64, dy: f64, steps: usize) {
    let vp = app.store.viewport();
    let (x0, y0) = app.mouse_pos;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let pos = PhysicalPosition::new(x0 + dx * t * vp.scale, y0 + dy * t * vp.scale);
        app.handle_cursor_moved(pos);
    }
}

/// Un clic complet à une position **écran** : appui puis relâchement.
pub(super) fn click_at(app: &mut GlucoseApp, sx: f64, sy: f64) {
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);
}

pub(super) fn release(app: &mut GlucoseApp) {
    app.handle_mouse_up(MouseButton::Left);
}

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

// ── Images ──────────────────────────────────────────────────────────────────

#[test]
fn test_resize_1_the_right_handle_of_an_image_keeps_its_left_edge_fixed() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let start = image_box(&app, "I1");
    assert_eq!(start, AlignRect::new(-100.0, -50.0, 200.0, 100.0));

    press_handle(&mut app, start, Handle::Right);
    assert!(
        app.resize_session.is_some(),
        "l'appui sur la poignée ouvre le geste"
    );
    assert!(!app.is_dragging_item, "et n'ouvre pas un déplacement");
    drag_by(&mut app, 60.0, 0.0, 6);
    release(&mut app);

    let after = image_box(&app, "I1");
    assert!(approx(after.left, -100.0), "bord gauche fixe : {after:?}");
    assert!(approx(after.width, 260.0), "{after:?}");
    assert!(
        approx(after.height, 100.0),
        "un côté ne change qu'une dimension : {after:?}"
    );
    assert!(app.resize_session.is_none());
    assert!(app.is_dirty(), "redimensionner modifie le document");
}

#[test]
fn test_resize_1_every_handle_of_an_image_anchors_the_opposite_side() {
    for handle in Handle::ALL {
        let mut app = app();
        with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
        let start = image_box(&app, "I1");
        // Shift : rapport libre, pour lire chaque bord indépendamment.
        app.modifiers = ModifiersState::SHIFT;
        press_handle(&mut app, start, handle);
        drag_by(&mut app, 20.0, -10.0, 4);
        release(&mut app);
        let after = image_box(&app, "I1");
        let (l0, t0, r0, b0) = (
            start.left,
            start.top,
            start.left + start.width,
            start.top + start.height,
        );
        let (l, t, r, b) = (
            after.left,
            after.top,
            after.left + after.width,
            after.top + after.height,
        );
        let name = handle.as_str();
        assert!(
            approx(l, if handle.moves_left() { l0 + 20.0 } else { l0 }),
            "{name} gauche {l}"
        );
        assert!(
            approx(r, if handle.moves_right() { r0 + 20.0 } else { r0 }),
            "{name} droite {r}"
        );
        assert!(
            approx(t, if handle.moves_top() { t0 - 10.0 } else { t0 }),
            "{name} haut {t}"
        );
        assert!(
            approx(b, if handle.moves_bottom() { b0 - 10.0 } else { b0 }),
            "{name} bas {b}"
        );
    }
}

#[test]
fn test_resize_3_an_image_corner_keeps_its_ratio_and_shift_frees_it() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let start = image_box(&app, "I1");

    press_handle(&mut app, start, Handle::BottomRight);
    drag_by(&mut app, 100.0, 0.0, 5);
    release(&mut app);
    let kept = image_box(&app, "I1");
    assert!(
        approx(kept.width / kept.height, 2.0),
        "rapport conservé : {kept:?}"
    );
    assert!(kept.width > 200.0 && kept.height > 100.0, "{kept:?}");
    assert!(
        approx(kept.left, -100.0) && approx(kept.top, -50.0),
        "ancre haut-gauche : {kept:?}"
    );

    render(&mut app);
    app.modifiers = ModifiersState::SHIFT;
    press_handle(&mut app, kept, Handle::BottomRight);
    drag_by(&mut app, 50.0, 0.0, 5);
    release(&mut app);
    let freed = image_box(&app, "I1");
    assert!(approx(freed.width, kept.width + 50.0), "{freed:?}");
    assert!(
        approx(freed.height, kept.height),
        "Shift libère le rapport : {freed:?}"
    );
}

#[test]
fn test_resize_2_an_image_cannot_be_pulled_below_its_minimum_nor_flipped() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let start = image_box(&app, "I1");
    app.modifiers = ModifiersState::SHIFT;
    press_handle(&mut app, start, Handle::BottomRight);
    drag_by(&mut app, -900.0, -900.0, 9);
    release(&mut app);
    let after = image_box(&app, "I1");
    assert!(
        approx(after.width, glucose_core::resize::MIN_IMAGE_SIDE),
        "{after:?}"
    );
    assert!(
        approx(after.height, glucose_core::resize::MIN_IMAGE_SIDE),
        "{after:?}"
    );
    assert!(
        approx(after.left, -100.0) && approx(after.top, -50.0),
        "l'ancre tient : {after:?}"
    );
}

// ── Undo, Échap ─────────────────────────────────────────────────────────────

#[test]
fn test_undo_1_a_gesture_of_many_moves_is_one_undo_entry() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let entries = app.store.undo_depth();
    let start = image_box(&app, "I1");

    press_handle(&mut app, start, Handle::Right);
    drag_by(&mut app, 80.0, 0.0, 40);
    release(&mut app);
    assert!(approx(image_box(&app, "I1").width, 280.0));
    assert_eq!(
        app.store.undo_depth(),
        entries + 1,
        "quarante mouvements, une entrée"
    );

    app.modifiers = ModifiersState::CONTROL;
    app.handle_shortcut_input(&Key::Character("z".into()), ElementState::Pressed);
    assert_eq!(
        image_box(&app, "I1"),
        start,
        "Ctrl+Z rend la taille d'avant, d'un coup"
    );
}

#[test]
fn test_a_click_on_a_handle_without_moving_leaves_no_undo_entry() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let entries = app.store.undo_depth();
    let version = app.store.version;
    let rect = image_box(&app, "I1");
    press_handle(&mut app, rect, Handle::Left);
    release(&mut app);
    assert_eq!(app.store.undo_depth(), entries);
    assert_eq!(
        app.store.version, version,
        "rien n'a changé : pas d'entrée d'undo, pas de « modifié »"
    );
}

#[test]
fn test_escape_during_the_gesture_restores_the_start_size_and_leaves_no_entry() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let entries = app.store.undo_depth();
    let start = image_box(&app, "I1");

    press_handle(&mut app, start, Handle::BottomRight);
    drag_by(&mut app, 100.0, 100.0, 5);
    assert!(
        image_box(&app, "I1").width > 200.0,
        "le nœud suit pendant le geste"
    );

    app.handle_shortcut_input(&Key::Named(NamedKey::Escape), ElementState::Pressed);
    assert_eq!(
        image_box(&app, "I1"),
        start,
        "Échap rend la taille de départ"
    );
    assert!(app.resize_session.is_none());
    assert_eq!(app.store.undo_depth(), entries, "aucune entrée d'undo");
    assert!(app.store.can_undo() || entries == 0);

    // Le relâchement qui suit ne rouvre rien et n'écrit rien.
    drag_by(&mut app, 50.0, 50.0, 2);
    release(&mut app);
    assert_eq!(image_box(&app, "I1"), start);
    assert_eq!(app.store.undo_depth(), entries);
}

// ── Curseur ─────────────────────────────────────────────────────────────────

#[test]
fn test_the_cursor_announces_the_gesture_over_a_handle_before_any_click() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let rect = image_box(&app, "I1");
    let vp = app.store.viewport();
    for (handle, expected) in [
        (Handle::Right, CursorIcon::EwResize),
        (Handle::Top, CursorIcon::NsResize),
        (Handle::TopLeft, CursorIcon::NwseResize),
        (Handle::BottomLeft, CursorIcon::NeswResize),
    ] {
        let (hx, hy) = handle.position_on(rect);
        let (sx, sy) = vp.vers_l_ecran((hx, hy));
        app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
        assert_eq!(app.hovered_handle(), Some(handle));
        assert_eq!(app.current_cursor(), expected, "{}", handle.as_str());
    }
    // Au milieu de l'image : la flèche.
    let (sx, sy) = vp.vers_l_ecran((0.0, 0.0));
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    assert_eq!(app.current_cursor(), CursorIcon::Default);
    // Et pendant le geste, le curseur reste celui de la poignée tenue.
    press_handle(&mut app, rect, Handle::Bottom);
    assert_eq!(app.current_cursor(), CursorIcon::NsResize);
    release(&mut app);
}

#[test]
fn test_pick_1_a_handle_wins_over_the_node_and_the_node_over_the_canvas() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let rect = image_box(&app, "I1");
    // Clic au centre : déplacement, pas redimensionnement.
    let vp = app.store.viewport();
    let (sx, sy) = vp.vers_l_ecran((0.0, 0.0));
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    assert!(app.is_dragging_item && app.resize_session.is_none());
    release(&mut app);
    // Clic sur la poignée : redimensionnement.
    press_handle(&mut app, rect, Handle::TopRight);
    assert!(app.resize_session.is_some() && !app.is_dragging_item);
    release(&mut app);
    // Clic dans le vide : sélection élastique.
    let (sx, sy) = vp.vers_l_ecran((500.0, 500.0));
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    assert!(app.selection_box.is_some() && app.resize_session.is_none());
    release(&mut app);
}

// ── Cartes, pense-bêtes, membranes ──────────────────────────────────────────

#[test]
fn test_text_fit_1_narrowing_a_card_reflows_its_text_and_its_height_follows() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let text = "Une carte de texte redimensionnée en largeur reflue son texte, et sa hauteur suit.";
    app.store
        .add_annotation(&board, text_card("T1", -100.0, -40.0, 400.0, text));
    app.fit_text_card_height("T1");
    render(&mut app);
    let start = ann_box(&app, "T1");
    assert!(approx(start.width, 400.0));

    press_handle(&mut app, start, Handle::Right);
    drag_by(&mut app, -220.0, 300.0, 6);
    release(&mut app);
    let after = ann_box(&app, "T1");
    assert!(approx(after.width, 180.0), "{after:?}");
    assert!(
        after.height > start.height,
        "plus de lignes, carte plus haute : {after:?} vs {start:?}"
    );
    assert!(
        approx(after.top, start.top),
        "la hauteur suit le texte, le haut ne bouge pas"
    );
    let expected = text_card_fit_height(&app.renderer.typography, &app.renderer.math, text, 180.0);
    assert!(
        approx(after.height, expected),
        "hauteur du document = hauteur reflué"
    );
}

/// La hauteur d'une carte se tire — et son texte en est le **plancher**.
///
/// La règle inverse tenait ici : ni poignée haute ni poignée basse, la hauteur suivant le
/// texte et rien d'autre. Viser le milieu du bord haut ne trouvait donc rien — ce qui se lit
/// comme une zone de clic trop petite, pas comme une poignée absente.
///
/// Tirer vers le haut agrandit ; tirer vers le bas s'arrête sur le texte, sans jamais le
/// couper. La liberté n'empêche pas la contrainte.
#[test]
fn test_text_fit_1_the_height_is_free_above_the_text_and_blocked_below() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, text_card("T1", -100.0, -40.0, 240.0, "hello"));
    app.fit_text_card_height("T1");
    render(&mut app);
    let rect = ann_box(&app, "T1");
    let plancher = rect.height;

    // Tirer le bord bas vers le bas : la carte grandit.
    press_handle(&mut app, rect, Handle::Bottom);
    assert!(app.resize_session.is_some(), "la poignée basse existe");
    drag_by(&mut app, 0.0, 120.0, 4);
    release(&mut app);
    let grande = ann_box(&app, "T1");
    assert!(
        grande.height > plancher + 100.0,
        "tirée à {} alors que le plancher vaut {plancher}",
        grande.height
    );

    // La rendre plus petite que son texte : le geste s'arrête sur le plancher.
    press_handle(&mut app, grande, Handle::Bottom);
    drag_by(&mut app, 0.0, -400.0, 4);
    release(&mut app);
    let serree = ann_box(&app, "T1");
    assert!(
        approx(serree.height, plancher),
        "le texte est un plancher : {} contre {plancher}",
        serree.height
    );
}

#[test]
fn test_text_fit_1_committing_a_text_edit_writes_the_fitted_height() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, text_card("T1", 0.0, 0.0, 240.0, "une ligne"));
    app.fit_text_card_height("T1");
    let one_line = ann_box(&app, "T1").height;
    let entries = app.store.undo_depth();

    app.start_text_edit("T1".into(), "une ligne\ndeux\ntrois".into());
    app.commit_editing();
    let three_lines = ann_box(&app, "T1").height;
    assert!(three_lines > one_line, "{three_lines} <= {one_line}");
    assert_eq!(
        app.store.undo_depth(),
        entries + 1,
        "une saisie = une entrée d'undo"
    );
    assert!(app.store.undo());
    assert!(
        approx(ann_box(&app, "T1").height, one_line),
        "Ctrl+Z rend le texte ET la hauteur d'avant"
    );
}

#[test]
fn test_a_sticky_and_a_membrane_resize_from_any_side() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        Annotation::Sticky {
            id: "S1".into(),
            x: -300.0,
            y: -200.0,
            width: Some(160.0),
            height: Some(120.0),
            text: "note".into(),
            font_size: None,
            color: None,
            bg_color: None,
            cursor_pos: None,
            operator: None,
            source_file: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Default::default(),
        },
    );
    app.store.add_annotation(
        &board,
        Annotation::Membrane {
            id: "M1".into(),
            x: 100.0,
            y: 50.0,
            width: 320.0,
            height: 240.0,
            color: None,
            text: None,
            mode: glucose_core::types::MembraneMode::Classic,
            curtains: Vec::new(),
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Default::default(),
        },
    );
    app.store.select_annotation("S1".into(), false);
    render(&mut app);
    let rect = ann_box(&app, "S1");
    press_handle(&mut app, rect, Handle::Top);
    drag_by(&mut app, 0.0, -30.0, 3);
    release(&mut app);
    let sticky = ann_box(&app, "S1");
    assert_eq!(
        sticky,
        AlignRect::new(-300.0, -230.0, 160.0, 150.0),
        "le bas reste, le haut monte"
    );

    app.store.select_annotation("M1".into(), false);
    render(&mut app);
    let rect = ann_box(&app, "M1");
    press_handle(&mut app, rect, Handle::BottomLeft);
    drag_by(&mut app, -40.0, 60.0, 4);
    release(&mut app);
    let membrane = ann_box(&app, "M1");
    assert_eq!(
        membrane,
        AlignRect::new(60.0, 50.0, 360.0, 300.0),
        "le coin haut-droit reste"
    );
}

// ── Magnétisme ──────────────────────────────────────────────────────────────

#[test]
fn test_snap_1_the_pulled_edge_snaps_to_a_neighbour_and_shows_a_guide() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    with_image(&mut app, "REF", 400.0, 300.0, 100.0, 100.0); // bord gauche à 350
    app.store.select_image("I1".into(), false);
    render(&mut app);
    let start = image_box(&app, "I1");
    app.modifiers = ModifiersState::SHIFT;
    press_handle(&mut app, start, Handle::Right);
    // Le bord droit va de 100 à 346 : à 4 unités du bord de REF, le lâcher l'y posera.
    drag_by(&mut app, 246.0, 0.0, 3);
    let during = image_box(&app, "I1");
    assert!(approx(during.left + during.width, 346.0), "{during:?}");
    assert_eq!(
        app.active_guides.x,
        Some(vec![350.0]),
        "le guide est visible pendant le geste"
    );
    release(&mut app);
    assert_eq!(
        app.active_guides,
        SnapGuides::default(),
        "et disparaît après"
    );
    let after = image_box(&app, "I1");
    assert!(approx(after.left + after.width, 350.0), "{after:?}");

    app.ui.smart_align = false;
    render(&mut app);
    let start = image_box(&app, "I1");
    press_handle(&mut app, start, Handle::Right);
    drag_by(&mut app, -4.0, 0.0, 2);
    release(&mut app);
    let free = image_box(&app, "I1");
    assert!(
        approx(free.left + free.width, 346.0),
        "aimant coupé : {free:?}"
    );
}

// ── Enregistrement ──────────────────────────────────────────────────────────

#[test]
fn test_persist_1_a_resized_image_survives_save_and_reopen() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let rect = image_box(&app, "I1");
    press_handle(&mut app, rect, Handle::BottomRight);
    drag_by(&mut app, 100.0, 50.0, 4);
    release(&mut app);
    let resized = image_box(&app, "I1");
    assert!(
        approx(resized.width, 300.0) && approx(resized.height, 150.0),
        "{resized:?}"
    );

    let dir = crate::epreuve::Dossier::nouveau("resize");
    let path = dir.join("resized.glucose");
    app.save_to(path.clone());
    assert!(!app.is_dirty(), "enregistré");

    // Une seule fenêtre écrit un document : celle-ci le ferme avant qu'une autre le rouvre.
    assert!(app.fermer_le_document());
    let mut reopened = GlucoseApp::new();
    reopened.open_from(path);
    assert_eq!(
        image_box(&reopened, "I1"),
        resized,
        "la taille est là au réveil"
    );
    drop((app, reopened));
}

#[test]
fn test_text_fit_1_an_older_document_gets_its_card_heights_fitted_on_open() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    // Une carte « d'avant » : quatre lignes rangées dans 48 unités de haut.
    app.store.add_annotation(
        &board,
        text_card("T1", 0.0, 0.0, 240.0, "un\ndeux\ntrois\nquatre"),
    );
    let dir = crate::epreuve::Dossier::nouveau("fit");
    let path = dir.join("old.glucose");
    app.save_to(path.clone());

    // Une seule fenêtre écrit un document : celle-ci le ferme avant qu'une autre le rouvre.
    assert!(app.fermer_le_document());
    let mut reopened = GlucoseApp::new();
    reopened.open_from(path);
    let fitted = ann_box(&reopened, "T1").height;
    assert!(approx(
        fitted,
        text_card_fit_height(
            &reopened.renderer.typography,
            &reopened.renderer.math,
            "un\ndeux\ntrois\nquatre",
            240.0
        )
    ));
    assert!(fitted > 48.0);
    assert!(
        !reopened.is_dirty(),
        "recaler à l'ouverture n'est pas une modification"
    );
    drop((app, reopened));
}

// ── La rotation (fiche 03 § 2.11) ─────────────────────────────────────────────

/// Une image de 200 × 100 centrée à l'origine, seule et sélectionnée.
fn app_avec_image() -> (GlucoseApp, AlignRect) {
    let mut app = app();
    with_image(&mut app, "img", 0.0, 0.0, 200.0, 100.0);
    let rect = image_box(&app, "img");
    (app, rect)
}

fn angle(app: &GlucoseApp) -> f64 {
    app.store
        .active_board()
        .and_then(|b| b.images.iter().find(|i| i.id == "img"))
        .map(|i| i.rotation)
        .expect("image")
}

fn taille(app: &GlucoseApp) -> (f64, f64) {
    let r = image_box(app, "img");
    (r.width, r.height)
}

/// `Alt` sur un coin fait tourner ; la taille, elle, ne bouge pas.
#[test]
fn test_alt_sur_un_coin_fait_tourner_au_lieu_de_redimensionner() {
    let (mut app, rect) = app_avec_image();
    let avant = taille(&app);
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, rect, Handle::BottomRight);
    // Le coin bas-droit emmené vers le bas-gauche : un demi-tour d'azimut.
    drag_by(&mut app, -rect.width, 0.0, 4);
    release(&mut app);

    assert!(angle(&app).abs() > 0.1, "l'image n'a pas tourné");
    assert_eq!(taille(&app), avant, "et sa taille n'a pas bougé");
}

/// Relâcher `Alt` en cours de geste ne le transforme pas en redimensionnement : le mode est
/// décidé à l'appui.
#[test]
fn test_le_mode_de_rotation_est_decide_a_lappui() {
    let (mut app, rect) = app_avec_image();
    let avant = taille(&app);
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, rect, Handle::BottomRight);
    app.modifiers = ModifiersState::empty();
    drag_by(&mut app, -rect.width, 0.0, 4);
    release(&mut app);

    assert!(angle(&app).abs() > 0.1, "le geste est resté une rotation");
    assert_eq!(taille(&app), avant);
}

/// Une rotation est **un** geste annulable, comme un redimensionnement.
#[test]
fn test_une_rotation_est_un_seul_geste_annulable() {
    let (mut app, rect) = app_avec_image();
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, rect, Handle::TopRight);
    drag_by(&mut app, -40.0, 60.0, 6);
    release(&mut app);
    assert!(angle(&app).abs() > 1e-6);

    assert!(app.store.undo());
    assert_eq!(angle(&app), 0.0, "un seul Ctrl+Z ramène l'angle de départ");
}

// ── Le recadrage à la main (RECADRAGE-1) ─────────────────────────────────────

fn crop(app: &GlucoseApp) -> glucose_core::types::Recadrage {
    app.store
        .active_board()
        .and_then(|b| b.images.iter().find(|i| i.id == "img"))
        .map(|i| i.crop)
        .expect("image")
}

/// `Alt` sur un **côté** recadre : ni rotation, ni redimensionnement.
///
/// Ce test disait l'inverse — « `Alt` sur un côté redimensionne toujours », parce qu'un côté
/// n'a pas d'azimut propre. C'était vrai, et c'était un geste sans effet propre ; `Alt` y a
/// acquis un sens, donc le test devient exact **et** plus exigeant : le bord droit tiré de
/// soixante vers la gauche retire trois dixièmes de la source à droite, la boîte perd soixante
/// unités par la droite et **pas une** par la gauche, et l'angle ne bouge pas.
#[test]
fn test_alt_sur_un_cote_recadre_au_lieu_de_redimensionner() {
    let (mut app, rect) = app_avec_image();
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, rect, Handle::Right);
    drag_by(&mut app, -60.0, 0.0, 3);
    release(&mut app);

    assert_eq!(angle(&app), 0.0, "aucune rotation");
    let (g, h, d, b) = crop(&app).marges();
    assert!(
        (d - 0.3).abs() < 1e-9,
        "trois dixiemes retires a droite : {d}"
    );
    assert_eq!((g, h, b), (0.0, 0.0, 0.0));
    let apres = image_box(&app, "img");
    assert!(
        approx(apres.left, rect.left),
        "le bord gauche n'a pas bouge"
    );
    assert!(
        approx(apres.width, rect.width - 60.0),
        "la boite a perdu soixante"
    );
    assert!(approx(apres.height, rect.height), "et rien en hauteur");
}

/// Le geste est décidé à l'appui : relâcher `Alt` en route ne le rend pas au redimensionnement.
#[test]
fn test_le_mode_de_recadrage_est_decide_a_lappui() {
    let (mut app, rect) = app_avec_image();
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, rect, Handle::Left);
    app.modifiers = ModifiersState::empty();
    drag_by(&mut app, 40.0, 0.0, 4);
    release(&mut app);

    assert!(
        (crop(&app).marges().0 - 0.2).abs() < 1e-9,
        "le geste est reste un recadrage"
    );
    assert!(approx(image_box(&app, "img").left, rect.left + 40.0));
}

/// Un recadrage est **un** geste annulable, et `Échap` en cours de route n'en laisse rien.
#[test]
fn test_un_recadrage_est_un_seul_geste_annulable() {
    let (mut app, rect) = app_avec_image();
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, rect, Handle::Top);
    drag_by(&mut app, 0.0, 25.0, 5);
    release(&mut app);
    assert!(!crop(&app).est_entier());

    assert!(app.store.undo());
    assert!(
        crop(&app).est_entier(),
        "un seul Ctrl+Z rend l'image entiere"
    );
    assert_eq!(image_box(&app, "img"), rect, "et sa boite de depart");

    // Échap pendant le geste : rien ne reste, ni dans le document ni dans la pile.
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, rect, Handle::Bottom);
    drag_by(&mut app, 0.0, -30.0, 3);
    assert!(app.cancel_resize());
    assert!(crop(&app).est_entier());
    assert_eq!(image_box(&app, "img"), rect);
}

/// Tirer un bord **vers l'extérieur** rend ce qu'on avait retiré, et s'arrête à l'image : on
/// ne montre pas des pixels qui n'existent pas.
#[test]
fn test_tirer_vers_l_exterieur_rend_ce_qu_on_avait_retire_et_pas_plus() {
    let (mut app, rect) = app_avec_image();
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, rect, Handle::Right);
    drag_by(&mut app, -60.0, 0.0, 3);
    release(&mut app);
    let cadree = image_box(&app, "img");

    // Le même bord, tiré de deux cents vers la droite : bien au-delà des soixante retirés.
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, cadree, Handle::Right);
    drag_by(&mut app, 200.0, 0.0, 4);
    release(&mut app);

    assert!(
        crop(&app).est_entier(),
        "l'image est revenue entiere, et pas au-dela"
    );
    assert_eq!(image_box(&app, "img"), rect, "a sa boite de depart");
}

/// Sur une image **tournée**, le bord recule le long de son propre axe.
///
/// Un quart de tour, puis le bord « droit » de l'image tiré : à l'écran, ce bord est en bas,
/// et c'est vers le haut que la boîte doit reculer — la hauteur à l'écran diminue, la largeur
/// à l'écran ne bouge pas.
#[test]
fn test_sur_une_image_tournee_le_bord_recule_le_long_de_son_axe() {
    let (mut app, rect) = app_avec_image();
    let board = app.store.project.active_board_id.clone();
    app.store.update_image(&board, "img", |img| {
        img.rotation = std::f64::consts::FRAC_PI_2
    });
    app.store.journal.clear();
    let centre_avant = (rect.left + rect.width / 2.0, rect.top + rect.height / 2.0);

    app.modifiers = ModifiersState::ALT;
    // La poignée « droite » de l'image se trouve, à l'écran, sous son centre. Le curseur s'y
    // place d'abord : `drag_by` part de la position écran du pointeur, et l'ouvrir en monde
    // sans la poser lui ferait partir d'un coin de l'écran — c'est ce que la première version
    // de ce test a fait, et le recadrage est allé au maximum.
    let vp = app.store.viewport();
    let (sx, sy) = vp.vers_l_ecran((centre_avant.0, centre_avant.1 + rect.width / 2.0));
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    assert!(
        app.resize_session.is_some(),
        "la poignee droite de l'image tournee doit etre sous le curseur"
    );
    drag_by(&mut app, 0.0, -50.0, 4);
    release(&mut app);

    let (g, _, d, _) = crop(&app).marges();
    assert!(
        (d - 0.25).abs() < 1e-9 || (g - 0.25).abs() < 1e-9,
        "un quart retire : {g} {d}"
    );
    let img = app
        .store
        .active_board()
        .and_then(|b| b.images.iter().find(|i| i.id == "img"))
        .cloned()
        .expect("image");
    // La boîte du modèle (non tournée) a perdu cinquante de LARGEUR ; à l'écran c'est la
    // hauteur qui a diminué, et le centre s'est déplacé verticalement.
    assert!(
        approx(img.width, rect.width - 50.0),
        "largeur : {}",
        img.width
    );
    assert!(approx(img.height, rect.height), "hauteur : {}", img.height);
    assert!(
        approx(img.x, centre_avant.0),
        "le centre n'a pas bouge en x : {}",
        img.x
    );
    assert!(
        (img.y - centre_avant.1).abs() > 1.0,
        "mais il a bouge en y : {}",
        img.y
    );
}

/// Le résultat ne dépend pas du nombre d'événements reçus (ROT-1).
#[test]
fn test_la_rotation_ne_depend_pas_de_la_frequence_de_la_souris() {
    let mut angles = Vec::new();
    for steps in [1usize, 3, 17] {
        let (mut app, rect) = app_avec_image();
        app.modifiers = ModifiersState::ALT;
        press_handle(&mut app, rect, Handle::BottomRight);
        drag_by(&mut app, -70.0, 30.0, steps);
        release(&mut app);
        angles.push(angle(&app));
    }
    assert!(
        angles.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-9),
        "trois cadences, trois angles : {angles:?}"
    );
}

/// Un long texte reste cliquable **sur toute sa hauteur**.
///
/// Signalement : « lorsqu'il y a des trop longs textes, parfois ils deviennent impossibles à
/// sélectionner ». Ce test le reproduit avant d'énoncer quoi que ce soit — une carte dont le
/// texte déborde largement sa hauteur déclarée, et un clic tout en bas.
///
/// Le suspect est la divergence habituelle : la mise en page dessine `height.max(besoin)`,
/// donc une carte plus haute que ce que le document déclare, pendant que l'arbitre de clic
/// interroge la boîte du document. Le bas de la carte se voit alors sans se cliquer.
#[test]
fn test_a_long_text_stays_clickable_down_to_its_last_line() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let long = "Une phrase assez longue pour occuper sa ligne entière. ".repeat(20);
    // Par la **fabrique**, celle que tout site de création doit emprunter : c'est elle qui
    // mesure, et le collage la contournait.
    let carte = crate::interactions::tools::text_card(
        &app.renderer.typography,
        &app.renderer.math,
        "T1",
        0.0,
        0.0,
        long.clone(),
    );
    app.store.add_annotation(&board, carte);
    render(&mut app);

    let boite = ann_box(&app, "T1");
    let dessinee = crate::renderer::card::text_card_fit_height(
        &app.renderer.typography,
        &app.renderer.math,
        &long,
        boite.width,
    );
    assert!(
        (boite.height - dessinee).abs() < 1.0,
        "la boîte du document ({}) doit être celle qui se dessine ({dessinee})",
        boite.height
    );
}

/// Aucune carte du témoin ne déclare une boîte plus petite que ce qu'elle dessine.
///
/// C'est la propriété générale dont le défaut des textes longs était un cas : la mise en page
/// prend le maximum de la hauteur déclarée et de celle du texte, tandis que l'arbitre de clic
/// interroge la boîte du document. Tant qu'elles peuvent diverger, une carte se voit sans se
/// cliquer — et rien ne le dit, puisque l'écran, lui, est juste.
///
/// L'égalité n'est pas exigée : la hauteur se tire au-dessus du texte. C'est **en dessous**
/// qu'il n'y a jamais rien à gagner.
#[test]
fn test_no_card_declares_a_box_smaller_than_it_draws() {
    let mut app = app();
    app.store = glucose_core::synth::witness();
    // Comme le fait l'ouverture d'un document : la normalisation est le pont entre un
    // noyau qui ne sait pas mesurer du texte et une boîte qui doit être celle de l'écran.
    // Sans elle, les cartes du témoin déclarent 48 et en dessinent deux cents.
    app.fit_all_text_cards();
    render(&mut app);

    let board = app.store.active_board().expect("un tableau").clone();
    for ann in &board.annotations {
        let (Some(texte), Some((largeur, hauteur))) = (ann.own_text(), ann.size()) else {
            continue;
        };
        if !matches!(ann, Annotation::Text { .. }) {
            continue;
        }
        let dessinee = crate::renderer::card::text_card_fit_height(
            &app.renderer.typography,
            &app.renderer.math,
            &texte,
            largeur,
        );
        assert!(
            hauteur + 1.0 >= dessinee,
            "{} déclare {hauteur} et dessine {dessinee}",
            ann.id()
        );
    }
}

/// ARROW-1 — un clic sur une flèche la sélectionne.
///
/// Elle ne l'était **jamais** : Tauri désigne la flèche sous le curseur par le DOM, et le
/// portage avait gardé le champ `arrow_id` sans le navigateur qui le remplissait. Le noyau a
/// beau savoir trier, cela ne vaut rien tant qu'aucun test ne prouve qu'un clic y arrive.
#[test]
fn test_arrow_1_a_click_on_an_arrow_selects_it() {
    use glucose_core::types::Annotation;

    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::arrow("A1", -200.0, 0.0, 200.0, 0.0));
    render(&mut app);

    // Un point du monde **sur** le trait, converti en écran comme le ferait la souris.
    let vp = app.store.active_board().expect("un tableau").viewport;
    let (sx, sy) = vp.vers_l_ecran((0.0, 0.0));
    click_at(&mut app, sx, sy);

    assert_eq!(
        app.store.selected_annotation_ids,
        vec!["A1".to_string()],
        "un clic sur le trait doit prendre la flèche"
    );
}

/// Et un clic à côté ne la prend pas : la bande a des bords.
#[test]
fn test_arrow_1_a_click_beside_the_arrow_takes_nothing() {
    use glucose_core::types::Annotation;

    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::arrow("A1", -200.0, 0.0, 200.0, 0.0));
    render(&mut app);

    let vp = app.store.active_board().expect("un tableau").viewport;
    let (sx, sy) = vp.vers_l_ecran((0.0, 200.0));
    click_at(&mut app, sx, sy);

    assert!(
        app.store.selected_annotation_ids.is_empty(),
        "deux cents unités plus bas, il n'y a rien à prendre"
    );
}

// ── DRAW-1 — dessiner par glisser ──────────────────────────────────────────

/// Un glisser avec l'outil Flèche trace la flèche de l'appui au relâchement.
#[test]
fn test_draw_1_dragging_the_arrow_tool_draws_the_arrow() {
    use glucose_core::types::Annotation;

    let mut app = app();
    app.ui.active_tool = crate::ui::ActiveTool::Arrow;
    let vp = app.store.active_board().expect("un tableau").viewport;
    let (sx, sy) = vp.vers_l_ecran((0.0, 0.0));

    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    drag_by(&mut app, 300.0, 120.0, 6);
    release(&mut app);

    let board = app.store.active_board().expect("un tableau");
    let Some(Annotation::Arrow { x, y, x2, y2, .. }) = board
        .annotations
        .iter()
        .find(|a| matches!(a, Annotation::Arrow { .. }))
    else {
        panic!("une flèche doit exister");
    };
    assert!(
        (*x).abs() < 1.0 && (*y).abs() < 1.0,
        "la queue est à l'appui"
    );
    assert!(
        (*x2 - 300.0).abs() < 1.0 && (*y2 - 120.0).abs() < 1.0,
        "la pointe suit la main : ({x2}, {y2})"
    );
}

/// **La flèche qu'on tire se voit pendant qu'on la tire** (GESTE-1) — son défaut : elle
/// restait invisible jusqu'au relâchement.
///
/// L'épreuve rend avec le moteur **de l'application**, qui a déjà dessiné avant le geste : un
/// moteur neuf indexerait le tableau à sa première image, flèche comprise, et passerait même
/// sans la correction.
#[test]
fn test_geste_1_la_fleche_se_voit_avant_le_relachement() {
    let mut app = app();
    let avant = render_frame(&mut app);
    app.ui.active_tool = crate::ui::ActiveTool::Arrow;
    let vp = app.store.active_board().expect("un tableau").viewport;
    let (sx, sy) = vp.vers_l_ecran((0.0, 0.0));
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    drag_by(&mut app, 300.0, 120.0, 6);
    assert!(app.store.in_live_edit(), "la main tient toujours la flèche");

    let pendant = render_frame(&mut app);
    // Le milieu du tracé, là où aucune pastille ne se pose : de l'encre, ou rien.
    let (mx, my) = vp.vers_l_ecran((150.0, 60.0));
    let encre = |p: &Pixmap| {
        let mut somme = 0u32;
        for dy in -3..=3 {
            for dx in -3..=3 {
                let x = (mx as i32 + dx) as u32;
                let y = (my as i32 + dy) as u32;
                let c = p.pixel(x, y).expect("dans l'image");
                somme += u32::from(c.red()) + u32::from(c.green()) + u32::from(c.blue());
            }
        }
        somme
    };
    assert!(
        encre(&pendant) > encre(&avant) + 200,
        "le milieu de la flèche porte de l'encre pendant le glisser : {} contre {}",
        encre(&pendant),
        encre(&avant)
    );
    release(&mut app);
}

/// **Un simple clic avec la flèche ne pose rien** (🐞 250) — ni un glisser revenu à son départ : pas de
/// geste à défaire, l'outil reste en main. Le glisser suivant trace.
#[test]
fn test_draw_1_un_clic_sans_glisser_ne_pose_rien() {
    let mut app = app();
    let vp = app.store.active_board().expect("un tableau").viewport;
    let (sx, sy) = vp.vers_l_ecran((0.0, 0.0));
    let posees = |app: &GlucoseApp| app.store.active_board().map(|b| b.annotations.len());
    let gestes = app.store.undo_depth();
    for aller_retour in [false, true] {
        app.ui.active_tool = crate::ui::ActiveTool::Arrow;
        app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
        app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
        if aller_retour {
            drag_by(&mut app, 200.0, 90.0, 5);
            drag_by(&mut app, -200.0, -90.0, 5);
        }
        release(&mut app);
        assert_eq!(posees(&app), Some(0), "{aller_retour}");
        assert_eq!(app.store.undo_depth(), gestes, "rien à défaire");
        assert!(app.store.selected_annotation_ids.is_empty());
        assert_eq!(app.ui.active_tool, crate::ui::ActiveTool::Arrow);
        let dit = app.ui.toast_message().unwrap_or_default();
        assert!(
            dit.starts_with("Rien de relié"),
            "rien n'est ajouté : {dit}"
        );
    }
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    drag_by(&mut app, 200.0, 90.0, 5);
    release(&mut app);
    assert_eq!(posees(&app), Some(1), "un vrai tracé");
}

/// Le tracé entier ne coûte **qu'une** entrée d'annulation.
#[test]
fn test_draw_1_the_whole_stroke_is_one_undo_entry() {
    let mut app = app();
    app.ui.active_tool = crate::ui::ActiveTool::Arrow;
    let vp = app.store.active_board().expect("un tableau").viewport;
    let (sx, sy) = vp.vers_l_ecran((0.0, 0.0));

    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    drag_by(&mut app, 300.0, 120.0, 10);
    release(&mut app);

    assert!(app.store.undo(), "le tracé doit s'annuler");
    let reste = app
        .store
        .active_board()
        .map(|b| b.annotations.len())
        .unwrap_or(9);
    assert_eq!(reste, 0, "une seule annulation efface toute la flèche");
}

/// **MIROIR-1 — `Alt` sur le côté droit d'une image retournée** rogne le bord GAUCHE de la photo,
/// qu'on voit à droite : la boîte perd soixante par la droite, comme une image à l'endroit, et
/// c'est l'autre côté de la photo qui part.
#[test]
fn test_miroir_1_alt_sur_le_cote_d_une_image_retournee_rogne_l_autre_cote_de_la_photo() {
    let (mut app, rect) = app_avec_image();
    let board = app.store.project.active_board_id.clone();
    app.store.update_image(&board, "img", |i| i.miroir = true);
    app.modifiers = ModifiersState::ALT;
    press_handle(&mut app, rect, Handle::Right);
    drag_by(&mut app, -60.0, 0.0, 3);
    release(&mut app);

    let (g, h, d, b) = crop(&app).marges();
    assert!(
        (g - 0.3).abs() < 1e-9,
        "trois dixiemes retires a gauche de la photo : {g}"
    );
    assert_eq!((h, d, b), (0.0, 0.0, 0.0));
    let apres = image_box(&app, "img");
    assert!(
        approx(apres.left, rect.left),
        "le bord gauche n'a pas bouge"
    );
    assert!(
        approx(apres.width, rect.width - 60.0),
        "la boite a perdu soixante"
    );
}

/// **Tirer la poignée qui mord le bouton du son ne touche pas au son** ; la toucher sans bouger le fait répondre.
#[test]
fn son_636_tirer_la_poignee_ne_coupe_pas_le_son() {
    use crate::renderer::video::commandes::{touche, Touche};
    let mut app = app();
    app.ui.scale_factor = 3.0;
    // Haute dans l'écran : la barre de ses gestes, à cette échelle, prend le tiers du bas.
    with_image(&mut app, "v", 0.0, -200.0, 400.0, 300.0);
    let board = app.store.project.active_board_id.clone();
    let img = &mut app.store.active_board_mut().expect("un tableau").images[0];
    (img.is_video, img.src) = (true, Some("absente.mp4".into()));
    app.store.select_image("v".into(), false);
    render(&mut app);
    app.renderer.magasin.basculer_la_video("absente.mp4");
    // Le fichier n'existe pas : en échec, elle n'aurait plus de bouton, et l'épreuve ne garderait rien.
    app.renderer.magasin.echecs.clear();
    let vp = app.store.viewport();
    let (x0, y0) = vp.vers_l_ecran((-200.0, -50.0));
    let aller = |app: &mut GlucoseApp, (x, y): (f64, f64)| {
        app.handle_cursor_moved(PhysicalPosition::new(x, y));
    };
    let mut points =
        (0..60).flat_map(|i| (0..60).map(move |j| (x0 + f64::from(i), y0 - f64::from(j))));
    let mordu = points.find(|p| {
        aller(&mut app, *p);
        let img = app.store.image(&board, "v").expect("la vidéo");
        app.hovered_handle().is_some() && touche(img, *p, &vp, true) == Some(Touche::Son)
    });
    let mordu = mordu.expect("la poignée mord le bouton du son");
    let son = |app: &GlucoseApp| {
        app.renderer
            .magasin
            .etat_video("absente.mp4")
            .expect("lancée")
            .son
    };
    let avant = son(&app);
    aller(&mut app, mordu);
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    let fin = (mordu.0 - 40.0, mordu.1 + 30.0);
    aller(&mut app, fin);
    app.handle_mouse_up(MouseButton::Left);
    let img = app.store.image(&board, "v").expect("la vidéo");
    assert!(img.width > 400.0, "la poignée l'agrandit");
    assert_eq!(
        touche(img, fin, &vp, true),
        Some(Touche::Son),
        "le lâcher est sur le bouton"
    );
    assert_eq!(son(&app), avant, "et le son ne change pas");
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(son(&app), !avant, "touchée sans bouger");
}
