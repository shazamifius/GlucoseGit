//! **RESIZE-4 — `Ctrl` redimensionne depuis le centre** (sa note du 27/11, `text-n3rk-2536`), à
//! la vraie souris : le bord d'en face suit en miroir, sur une image, un texte et un groupe ;
//! lâcher `Ctrl` en cours de geste rend l'ancre.

use super::tests::{
    ann_box, app, drag_by, image_box, press_handle, release, render, text_card, with_image,
};
use super::*;
use crate::renderer::card::text_card_fit_height;
use winit::keyboard::ModifiersState;

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn centre(r: AlignRect) -> (f64, f64) {
    (r.left + r.width / 2.0, r.top + r.height / 2.0)
}

#[test]
fn resize_4_ctrl_sur_le_bord_d_une_image_l_agrandit_des_deux_cotes_en_un_geste() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let entries = app.store.undo_depth();
    let start = image_box(&app, "I1");

    app.modifiers = ModifiersState::CONTROL;
    press_handle(&mut app, start, Handle::Right);
    drag_by(&mut app, 50.0, 0.0, 10);
    release(&mut app);
    let apres = image_box(&app, "I1");
    assert!(approx(apres.width, 300.0), "{apres:?}");
    assert!(
        approx(apres.left, start.left - 50.0),
        "le bord gauche suit en miroir"
    );
    assert!(approx(centre(apres).0, centre(start).0) && approx(apres.height, 100.0));
    assert_eq!(app.store.undo_depth(), entries + 1, "un seul geste");
}

/// `Ctrl` se lit à chaque mouvement, comme `Maj` : le lâcher rend l'ancre au bord d'en face, et
/// le geste repart de sa boîte de départ — rien ne reste du reflet.
#[test]
fn resize_4_lacher_ctrl_en_cours_de_geste_rend_l_ancre() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    let start = image_box(&app, "I1");

    app.modifiers = ModifiersState::CONTROL;
    press_handle(&mut app, start, Handle::Right);
    drag_by(&mut app, 25.0, 0.0, 5);
    assert!(approx(image_box(&app, "I1").left, start.left - 25.0));
    app.modifiers = ModifiersState::empty();
    drag_by(&mut app, 25.0, 0.0, 5);
    release(&mut app);
    let apres = image_box(&app, "I1");
    assert!(
        approx(apres.left, start.left) && approx(apres.width, 250.0),
        "{apres:?}"
    );
}

/// Un texte rétréci depuis le centre reflue : sa largeur est celle du reflet, et la hauteur
/// gagnée se partage entre le haut et le bas.
#[test]
fn resize_4_un_texte_retreci_depuis_le_centre_reflue_autour_de_son_centre() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let texte = "Une carte de texte rétrécie depuis son centre reflue son texte autour de lui.";
    app.store
        .add_annotation(&board, text_card("T1", -200.0, -40.0, 400.0, texte));
    app.fit_text_card_height("T1");
    render(&mut app);
    let start = ann_box(&app, "T1");

    app.modifiers = ModifiersState::CONTROL;
    press_handle(&mut app, start, Handle::Right);
    drag_by(&mut app, -100.0, 0.0, 6);
    release(&mut app);
    let apres = ann_box(&app, "T1");
    let attendue = text_card_fit_height(&app.renderer.typography, &app.renderer.math, texte, 200.0);
    assert!(approx(apres.width, 200.0), "{apres:?}");
    assert!(apres.height > start.height && approx(apres.height, attendue));
    let (c0, c1) = (centre(start), centre(apres));
    assert!(
        approx(c0.0, c1.0) && approx(c0.1, c1.1),
        "{start:?} → {apres:?}"
    );
}

/// Le coin d'un groupe tiré avec `Ctrl` le met à l'échelle autour de son centre : deux images
/// de part et d'autre de l'origine s'en éloignent autant l'une que l'autre.
#[test]
fn resize_4_ctrl_sur_le_coin_d_un_groupe_l_agrandit_autour_de_son_centre() {
    let mut app = app();
    with_image(&mut app, "a", -200.0, 0.0, 100.0, 100.0);
    with_image(&mut app, "b", 200.0, 0.0, 100.0, 100.0);
    app.store
        .set_selected_image_ids(vec!["a".into(), "b".into()]);
    let groupe = app.emprise_du_groupe().expect("un groupe");

    app.modifiers = ModifiersState::CONTROL;
    press_handle(&mut app, groupe, Handle::BottomRight);
    drag_by(&mut app, 250.0, 50.0, 5);
    release(&mut app);
    let (a, b) = (centre(image_box(&app, "a")), centre(image_box(&app, "b")));
    assert!(approx(a.0, -400.0) && approx(a.1, 0.0), "{a:?}");
    assert!(approx(b.0, 400.0) && approx(b.1, 0.0), "{b:?}");
    assert!(approx(image_box(&app, "a").width, 200.0));
}

/// Par un coin, le plancher du texte se mesure à la largeur du reflet, pas à celle que
/// l'ancre aurait donnée : écrasé vers le haut, le texte rétréci n'est jamais coupé. Le texte
/// est choisi pour que ces deux largeurs ne donnent pas la même hauteur — sinon l'épreuve ne
/// distinguerait rien, et elle le vérifie d'abord.
#[test]
fn resize_4_par_un_coin_le_texte_garde_le_plancher_de_sa_largeur_reflechie() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let texte = "Une phrase assez courte, ici.";
    let haut = |app: &GlucoseApp, l: f64| {
        text_card_fit_height(&app.renderer.typography, &app.renderer.math, texte, l)
    };
    assert!(
        approx(haut(&app, 300.0), haut(&app, 400.0)) && haut(&app, 200.0) > haut(&app, 300.0),
        "le texte ne départage pas les deux largeurs : {} {} {}",
        haut(&app, 160.0),
        haut(&app, 300.0),
        haut(&app, 400.0)
    );
    app.store
        .add_annotation(&board, text_card("T1", -200.0, -40.0, 400.0, texte));
    app.fit_text_card_height("T1");
    render(&mut app);
    let start = ann_box(&app, "T1");

    app.modifiers = ModifiersState::CONTROL;
    press_handle(&mut app, start, Handle::BottomRight);
    drag_by(&mut app, -100.0, -500.0, 6);
    release(&mut app);
    let apres = ann_box(&app, "T1");
    assert!(approx(apres.width, 200.0), "{apres:?}");
    let plancher = haut(&app, 200.0);
    assert!(
        apres.height >= plancher - 1e-6,
        "texte coupé : {apres:?}, {plancher}"
    );
}
