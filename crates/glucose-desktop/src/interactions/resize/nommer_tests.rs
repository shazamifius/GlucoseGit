//! 🐞 501 : le double-clic au milieu du bord d'une membrane choisie tombait sur sa poignée, et n'ouvrait pas son nom.

use super::tests::{app, drag_by, press_handle, release, render};
use super::Handle;
use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::types::Annotation;

const BOITE: Rect = Rect {
    left: 0.0,
    top: 0.0,
    width: 400.0,
    height: 300.0,
};

/// Une membrane sans nom, comme « Grouper » la laisse, choisie ou non.
fn une_membrane(choisie: bool) -> GlucoseApp {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let m = Annotation::membrane("m", BOITE.left, BOITE.top, BOITE.width, BOITE.height);
    app.store.add_annotation(&board, m);
    app.store.clear_selection();
    if choisie {
        app.store.select_annotation("m".into(), false);
    }
    render(&mut app);
    app
}

fn on_ecrit(app: &GlucoseApp) -> Option<&str> {
    app.editing_session.as_ref().map(|s| s.ann_id.as_str())
}

/// **Au milieu de chaque côté, choisie d'avance ou par le premier clic**, le double-clic écrit son nom ; un clic simple, non.
#[test]
fn bug_501_le_double_clic_sur_une_poignee_nomme_la_membrane() {
    for cote in [Handle::Top, Handle::Bottom, Handle::Left, Handle::Right] {
        for choisie in [true, false] {
            let mut app = une_membrane(choisie);
            press_handle(&mut app, BOITE, cote);
            release(&mut app);
            assert_eq!(on_ecrit(&app), None, "un clic, {cote:?}");
            render(&mut app);
            press_handle(&mut app, BOITE, cote);
            release(&mut app);
            assert_eq!(on_ecrit(&app), Some("m"), "{cote:?}, choisie : {choisie}");
            assert!(app.resize_session.is_none(), "rien ne se tire");
        }
    }
}

/// **La poignée se tire toujours** : un appui, et la membrane change de taille.
#[test]
fn bug_501_la_poignee_se_tire_toujours() {
    let mut app = une_membrane(true);
    press_handle(&mut app, BOITE, Handle::Right);
    drag_by(&mut app, 60.0, 0.0, 3);
    release(&mut app);
    let m = (app.store.active_board()).and_then(|b| b.annotation("m").and_then(Annotation::rect));
    assert!(m.is_some_and(|r| r.width > BOITE.width + 30.0), "{m:?}");
    assert_eq!(on_ecrit(&app), None);
}
