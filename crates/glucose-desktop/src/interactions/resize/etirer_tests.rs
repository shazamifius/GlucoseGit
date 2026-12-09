//! **Étirer, c'est pousser, à la souris** (fiche 278, Mary) : la poignée d'une étirée pousse ses
//! voisins pas à pas ; un contenu lâché ou tiré hors de sa boîte l'étire ; un seul `Ctrl+Z`.

use super::tests::{app, drag_by, press_handle, release, render};
use super::Handle;
use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, MembraneMode};

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = app.store.active_board().expect("un tableau");
    b.annotation(id)
        .and_then(Annotation::rect)
        .expect("une boîte")
}

fn carte(id: &str, (x, y): (f64, f64), (w, h): (f64, f64)) -> Annotation {
    let mut t = Annotation::text(id, x, y, "texte");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(w), Some(h));
    }
    t
}

/// Une étirée « E » (de -100,-100 sur 200 × 200), un contenu, un voisin à sa droite et un autre
/// derrière celui-là (une chaîne).
fn tableau_etire() -> GlucoseApp {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    let mut e = Annotation::membrane("E", -100.0, -100.0, 200.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut e {
        *mode = MembraneMode::Stretched;
    }
    let mut dedans = carte("dedans", (-80.0, -80.0), (100.0, 50.0));
    dedans.set_membrane_id(Some("E".into()));
    for a in [
        e,
        dedans,
        carte("v1", (140.0, -90.0), (80.0, 50.0)),
        carte("v2", (240.0, -90.0), (80.0, 50.0)),
    ] {
        app.store.add_annotation(&b, a);
    }
    app.renderer.sync_spatial_index(&app.store);
    app.store.select_annotation("E".into(), false);
    render(&mut app);
    app
}

/// **La poignée d'une étirée pousse ses voisins, en chaîne**, jamais l'un sur l'autre ; reculer
/// les ramène ; un seul `Ctrl+Z` rend la boîte et les deux voisins.
#[test]
fn etirer_1_la_poignee_pousse_en_chaine_et_un_ctrl_z_rend_tout() {
    let mut app = tableau_etire();
    let (e0, v10, v20) = (boite(&app, "E"), boite(&app, "v1"), boite(&app, "v2"));
    press_handle(&mut app, e0, Handle::Right);
    assert!(app.resize_session.is_some(), "la poignée est prise");
    drag_by(&mut app, 150.0, 0.0, 10);
    let (e, v1, v2) = (boite(&app, "E"), boite(&app, "v1"), boite(&app, "v2"));
    assert!(e.right() > v10.left, "elle a atteint son voisin : {e:?}");
    assert!(v1.left >= e.right(), "v1 est poussé : {e:?} {v1:?}");
    assert!(
        v2.left >= v1.right(),
        "v2 est poussé par v1 : {v1:?} {v2:?}"
    );
    assert!(app.renderer.glissements.ids().any(|i| i == "v1"));
    // (Le pointeur revient à 2 unités du départ : un mouvement nul n'écrit rien.)
    drag_by(&mut app, -148.0, 0.0, 10);
    assert_eq!(boite(&app, "v1"), v10, "reculer ramène v1");
    assert_eq!(boite(&app, "v2"), v20, "…et v2");
    drag_by(&mut app, 148.0, 0.0, 10);
    release(&mut app);
    assert!(app.store.undo());
    assert_eq!(boite(&app, "E"), e0, "un seul Ctrl+Z : la boîte");
    assert_eq!(boite(&app, "v1"), v10, "…v1");
    assert_eq!(boite(&app, "v2"), v20, "…et v2");
}

/// **Une étirée ne reste pas plus petite que son contenu** : tirée trop court, elle reprend la
/// taille de son contenu (plus l'écart) au lâcher, dans le même geste.
#[test]
fn etirer_2_tiree_trop_court_elle_reprend_son_contenu() {
    let mut app = tableau_etire();
    let b = app.store.project.active_board_id.clone();
    app.store
        .set_annotation_rect(&b, "E", Rect::new(-100.0, -100.0, 400.0, 200.0));
    app.store
        .set_annotation_rect(&b, "dedans", Rect::new(-80.0, -80.0, 250.0, 50.0));
    app.renderer.sync_spatial_index(&app.store);
    let e0 = boite(&app, "E");
    press_handle(&mut app, e0, Handle::Right);
    drag_by(&mut app, -230.0, 0.0, 10);
    release(&mut app);
    let (e, c) = (boite(&app, "E"), boite(&app, "dedans"));
    assert!(
        e.right() >= c.right() + 30.0,
        "elle reprend son contenu et son écart : {e:?} {c:?}"
    );
    assert!(app.store.undo());
    assert_eq!(boite(&app, "E"), e0, "un seul Ctrl+Z rend la boîte d'avant");
}

/// **Un contenu lâché à moitié dehors étire l'étirée et la fait pousser** : tiré de 90 unités vers
/// la droite (son centre reste dedans), il dépasse ; au lâcher, la boîte le contient, le voisin
/// s'écarte, et un seul `Ctrl+Z` défait le déplacement, l'étirement et la poussée.
#[test]
fn etirer_3_un_contenu_lache_a_moitie_dehors_etire_et_pousse() {
    use crate::canvas::world_to_screen;
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = tableau_etire();
    app.store.clear_selection();
    let (e0, c0, v0) = (boite(&app, "E"), boite(&app, "dedans"), boite(&app, "v1"));
    let vp = app.store.viewport();
    let (sx, sy) = world_to_screen(c0.left + 40.0, c0.top + 20.0, &vp);
    let ecran = (1440.0_f32, 900.0_f32);
    // Un premier clic le choisit, puis on le tire.
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_mouse_up(MouseButton::Left);
    app.last_click = None;
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    for i in 1..=9 {
        let x = sx + f64::from(i) * 10.0 * vp.scale;
        app.handle_cursor_moved(PhysicalPosition::new(x, sy));
    }
    app.handle_mouse_up(MouseButton::Left);
    let (e, c, v) = (boite(&app, "E"), boite(&app, "dedans"), boite(&app, "v1"));
    assert_eq!(
        app.store
            .project
            .annotation(&app.store.project.active_board_id, "dedans")
            .and_then(Annotation::membrane_id),
        Some("E"),
        "il est resté dans l'étirée"
    );
    assert!(
        c.right() > e0.right(),
        "il dépasse de l'ancienne boîte : {c:?}"
    );
    assert!(
        e.right() >= c.right() + 30.0,
        "elle le contient : {e:?} {c:?}"
    );
    assert!(v.left >= e.right(), "le voisin s'écarte : {e:?} {v:?}");
    assert!(app.store.undo());
    assert_eq!(boite(&app, "dedans"), c0, "un seul Ctrl+Z : le contenu");
    assert_eq!(boite(&app, "E"), e0, "…la boîte");
    assert_eq!(boite(&app, "v1"), v0, "…et le voisin");
}

/// **Revenir exactement au point d'appui rend la boîte de départ** : le dernier pas, de delta nul,
/// s'écrit comme les autres (il restait au pas d'avant).
#[test]
fn etirer_6_le_retour_exact_au_point_d_appui_rend_la_boite_de_depart() {
    let mut app = tableau_etire();
    let e0 = boite(&app, "E");
    press_handle(&mut app, e0, Handle::Right);
    drag_by(&mut app, 100.0, 0.0, 10);
    assert_ne!(boite(&app, "E"), e0);
    drag_by(&mut app, -100.0, 0.0, 10);
    assert_eq!(
        boite(&app, "E"),
        e0,
        "la boîte de départ, pas le pas d'avant"
    );
    release(&mut app);
}
