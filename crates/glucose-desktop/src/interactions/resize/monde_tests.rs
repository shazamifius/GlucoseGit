//! **La poignée bute sur le bord du monde** (🐞 182, le chef du 18/12 à 7 h 58 : « la même loi »),
//! jouée par la vraie poignée : le bord est un mur comme une photo verrouillée — ni le nœud tiré, ni
//! ce qu'il pousse n'en sortent.

use super::tests::{ann_box, app, drag_by, press_handle, release, render, text_card};
use super::Handle;
use crate::app::GlucoseApp;
use glucose_core::monde::MONDE;
use glucose_core::store::zones::ECART;

/// Une application qui regarde le coin bas droit du monde, avec ces textes (`id`, x, y, largeur).
fn au_coin(textes: &[(&str, f64, f64, f64)]) -> GlucoseApp {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.viewport.x = 400.0 - (MONDE - 300.0) * b.viewport.scale;
        b.viewport.y = 300.0 - (MONDE - 300.0) * b.viewport.scale;
    }
    for &(id, x, y, l) in textes {
        app.store
            .add_annotation(&board, text_card(id, x, y, l, "Bord"));
    }
    app.renderer.sync_spatial_index(&app.store);
    app.store.select_annotation(textes[0].0.into(), false);
    render(&mut app);
    app
}

/// **À droite, la poignée s'arrête à l'écart du bord** : tirée de 400 au-delà, la largeur gagne ce
/// qui reste jusqu'au mur, pas plus.
#[test]
fn bug_182_la_poignee_s_arrete_au_bord_du_monde() {
    let mut app = au_coin(&[("t", MONDE - 250.0, MONDE - 250.0, 150.0)]);
    let avant = ann_box(&app, "t");
    press_handle(&mut app, avant, Handle::Right);
    assert!(app.resize_session.is_some(), "la poignée est prise");
    drag_by(&mut app, 400.0, 0.0, 8);
    release(&mut app);
    let apres = ann_box(&app, "t");
    assert!(
        apres.right() <= MONDE - ECART + 0.5,
        "le texte ne sort pas du monde : {apres:?}"
    );
    assert!(
        apres.right() > MONDE - ECART - 2.0,
        "il gagne ce qui reste jusqu'au bord : {apres:?}"
    );
}

/// **Ce qu'elle pousse ne sort pas non plus** : la poignée de droite pousse un voisin vers le bord
/// du monde ; elle s'arrête quand il y arrive.
#[test]
fn bug_182_ce_que_la_poignee_pousse_reste_dans_le_monde() {
    let mut app = au_coin(&[
        ("t", MONDE - 450.0, MONDE - 250.0, 150.0),
        ("v", MONDE - 250.0, MONDE - 250.0, 150.0),
    ]);
    let avant = ann_box(&app, "t");
    press_handle(&mut app, avant, Handle::Right);
    assert!(app.resize_session.is_some(), "la poignée est prise");
    drag_by(&mut app, 400.0, 0.0, 8);
    release(&mut app);
    let (t, v) = (ann_box(&app, "t"), ann_box(&app, "v"));
    assert!(
        v.right() <= MONDE - ECART + 0.5,
        "le voisin poussé ne sort pas du monde : {v:?}"
    );
    assert!(t.width > avant.width, "le texte a grandi : {t:?}");
}

/// **🐞 193 : glissé à la souris, un nœud s'arrête au bord du monde** — il en sortait tout entier
/// (seul le déplacement au clavier lisait la borne).
#[test]
fn bug_193_glisse_a_la_souris_il_s_arrete_au_bord_du_monde() {
    let mut app = au_coin(&[("t", MONDE - 250.0, MONDE - 250.0, 150.0)]);
    let avant = ann_box(&app, "t");
    let (sx, sy) = (app.store.viewport()).vers_l_ecran((avant.left + 40.0, avant.top + 20.0));
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(winit::event::MouseButton::Left, 1440.0, 900.0);
    drag_by(&mut app, 0.0, 400.0, 8);
    release(&mut app);
    let apres = ann_box(&app, "t");
    assert!(
        (apres.bottom() - MONDE).abs() < 0.5 && apres.left == avant.left,
        "il va jusqu'au bord, pas au-delà : {apres:?}"
    );
}
