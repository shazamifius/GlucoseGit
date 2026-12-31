//! Relier en touchant deux textes, à la souris et au doigt (fiche 725).

use crate::app::GlucoseApp;
use crate::ui::ActiveTool;
use glucose_core::types::Annotation;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, MouseButton, Touch, TouchPhase};

const ECRAN: (u32, u32) = (1_200, 900);
const SUR_A: (f64, f64) = (130.0, 215.0);
const SUR_B: (f64, f64) = (730.0, 215.0);
const VIDE: (f64, f64) = (430.0, 640.0);

/// Deux textes que rien ne relie, la flèche en main.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
        b.viewport = Default::default();
    }
    for (id, x) in [("A", 100.0), ("B", 700.0)] {
        let texte = Annotation::text(id, x, 200.0, "un texte");
        app.store.add_annotation(&board, texte);
    }
    app.store.clear_selection();
    app.store.journal.clear();
    app.ui.current_toast = None;
    app.ui.active_tool = ActiveTool::Arrow;
    app.une_image_sans_fenetre(ECRAN);
    app
}

fn souris(app: &mut GlucoseApp, (x, y): (f64, f64)) {
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0 as f32, ECRAN.1 as f32);
    app.handle_mouse_up(MouseButton::Left);
    app.une_image_sans_fenetre(ECRAN);
}

fn doigt(app: &mut GlucoseApp, id: u64, phase: TouchPhase, (x, y): (f64, f64)) {
    app.toucher(&Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    });
}

fn du_doigt(app: &mut GlucoseApp, ou: (f64, f64)) {
    doigt(app, 1, TouchPhase::Started, ou);
    doigt(app, 1, TouchPhase::Ended, ou);
    app.une_image_sans_fenetre(ECRAN);
}

/// Les bouts de chaque flèche.
fn liens(app: &GlucoseApp) -> Vec<(Option<String>, Option<String>)> {
    let tableau = app.store.active_board().expect("un tableau");
    let bouts = |a: &Annotation| match a {
        Annotation::Arrow {
            source_id,
            target_id,
            ..
        } => Some((source_id.clone(), target_id.clone())),
        _ => None,
    };
    tableau.annotations.iter().filter_map(bouts).collect()
}

fn de_a_vers_b() -> Vec<(Option<String>, Option<String>)> {
    vec![(Some("A".into()), Some("B".into()))]
}

fn dit(app: &GlucoseApp) -> &str {
    app.ui.toast_message().unwrap_or_default()
}

/// **Toucher un texte, puis l'autre : ils sont reliés**, dans ce sens, d'un seul pas d'annulation.
#[test]
fn fleche_725_deux_touchers_relient() {
    for toucher in [souris, du_doigt] {
        let mut app = app();
        assert_eq!(dit(&app), "Glisse d'un texte à l'autre");
        toucher(&mut app, SUR_A);
        assert_eq!(app.ui.active_tool, ActiveTool::Arrow, "l'outil reste");
        assert_eq!(dit(&app), "Touche l'autre texte");
        assert!(
            app.cartes_designees().contains(&"A".to_string()),
            "il brille"
        );
        assert_eq!((liens(&app), app.store.can_undo()), (vec![], false));
        // Le même texte, une seconde fois : il attend toujours l'autre.
        toucher(&mut app, SUR_A);
        assert_eq!(dit(&app), "Touche l'autre texte");
        toucher(&mut app, SUR_B);
        assert_eq!(liens(&app), de_a_vers_b());
        assert_eq!(dit(&app), "Flèche ajoutée");
        assert_eq!(app.ui.active_tool, ActiveTool::Select, "l'outil se repose");
        assert_eq!(app.ui.depart, None);
        assert!(app.store.undo());
        assert_eq!(liens(&app), [], "un seul Ctrl+Z");
    }
}

/// **Toucher le vide renonce** au premier texte, sans poser l'outil ni rien dire de faux.
#[test]
fn fleche_725_le_vide_renonce() {
    let mut app = app();
    souris(&mut app, SUR_A);
    souris(&mut app, VIDE);
    assert_eq!(app.ui.active_tool, ActiveTool::Arrow);
    assert_eq!(dit(&app), "Glisse d'un texte à l'autre");
    souris(&mut app, SUR_B);
    assert_eq!(liens(&app), [], "B est le premier, plus le second");
    assert_eq!(dit(&app), "Touche l'autre texte");
}

/// **Un autre outil, un autre tableau, le texte effacé** : le premier touché s'oublie.
#[test]
fn fleche_725_le_premier_s_oublie() {
    type Entre = fn(&mut GlucoseApp);
    let entre: [Entre; 3] = [
        |app| {
            app.ui.active_tool = ActiveTool::Select;
            app.une_image_sans_fenetre(ECRAN);
            app.ui.active_tool = ActiveTool::Arrow;
        },
        |app| {
            // Une IA donne ses propres noms : le même peut vivre sur les deux.
            let autre = app.store.add_board("Autre");
            let homonyme = Annotation::text("A", 100.0, 200.0, "un autre");
            app.store.add_annotation(&autre, homonyme);
            app.store.set_active_board_id(autre);
        },
        |app| {
            let board = app.store.project.active_board_id.clone();
            app.store.remove_annotations(&board, &["A"]);
        },
    ];
    for (rang, geste) in entre.into_iter().enumerate() {
        let mut app = app();
        souris(&mut app, SUR_A);
        assert!(app.ui.depart.is_some());
        geste(&mut app);
        app.une_image_sans_fenetre(ECRAN);
        assert_eq!(app.ui.depart, None, "{rang}");
        app.ui.current_toast = None;
        app.une_image_sans_fenetre(ECRAN);
        assert_eq!(dit(&app), "Glisse d'un texte à l'autre", "{rang}");
    }
}

/// **Glisser marche comme avant**, un premier texte touché ou non : la flèche part d'où la main part.
#[test]
fn fleche_725_glisser_ne_change_pas() {
    let mut app = app();
    souris(&mut app, SUR_B);
    app.handle_cursor_moved(PhysicalPosition::new(SUR_A.0, SUR_A.1));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0 as f32, ECRAN.1 as f32);
    app.handle_cursor_moved(PhysicalPosition::new(VIDE.0, VIDE.1));
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(liens(&app), [(Some("A".into()), None)]);
}

/// **Deux doigts qui pincent ne relient rien** : le second finit le geste du premier, et le texte déjà touché attend encore.
#[test]
fn fleche_725_un_pincement_ne_relie_rien() {
    let mut app = app();
    du_doigt(&mut app, SUR_A);
    let avant = app.ui.depart.clone();
    assert!(avant.is_some());
    doigt(&mut app, 1, TouchPhase::Started, SUR_B);
    doigt(&mut app, 2, TouchPhase::Started, VIDE);
    doigt(&mut app, 2, TouchPhase::Ended, VIDE);
    doigt(&mut app, 1, TouchPhase::Ended, SUR_B);
    app.une_image_sans_fenetre(ECRAN);
    assert_eq!(liens(&app), []);
    assert_eq!(app.ui.depart, avant);
    // Le système qui reprend le doigt ne le fait pas oublier non plus.
    doigt(&mut app, 1, TouchPhase::Started, SUR_B);
    doigt(&mut app, 1, TouchPhase::Cancelled, SUR_B);
    assert_eq!((liens(&app), app.ui.depart.clone()), (vec![], avant));
}

/// Une flèche les relie déjà : la même question qu'en glissant.
#[test]
fn fleche_725_une_seconde_se_demande() {
    let mut app = app();
    for ou in [SUR_A, SUR_B] {
        souris(&mut app, ou);
    }
    app.ui.active_tool = ActiveTool::Arrow;
    for ou in [SUR_A, SUR_B] {
        souris(&mut app, ou);
    }
    let titre = app.ui.question.as_ref().map(|(q, _)| q.titre.as_str());
    assert_eq!(
        titre,
        Some(crate::interactions::fleche_en_double::DEJA_RELIES)
    );
    assert_eq!(liens(&app), de_a_vers_b());
}
