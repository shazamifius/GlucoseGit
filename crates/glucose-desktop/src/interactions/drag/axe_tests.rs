//! **Fiche 228 — glisser sur un axe, `Maj` tenu**, par le chemin de la souris : la main va
//! en biais, l'image ne bouge que sur l'axe où elle est allée le plus loin ; l'aimant ne la
//! ramène pas sur l'autre. Sans `Maj`, elle suit la main.

use super::tests::{app, press_on, release, with_image};
use crate::app::GlucoseApp;
use winit::dpi::PhysicalPosition;
use winit::keyboard::ModifiersState;

fn centre(app: &GlucoseApp, id: &str) -> (f64, f64) {
    let i = (app.store.active_board())
        .and_then(|b| b.images.iter().find(|i| i.id == id))
        .expect("image");
    (i.x, i.y)
}

/// Glisse en biais de (dx, dy) unités, en vingt pas.
fn en_biais(app: &mut GlucoseApp, (dx, dy): (f64, f64)) {
    let s = app.store.viewport().scale;
    let (x0, y0) = app.mouse_pos;
    for i in 1..=20 {
        let t = f64::from(i) / 20.0;
        app.handle_cursor_moved(PhysicalPosition::new(x0 + dx * t * s, y0 + dy * t * s));
    }
}

#[test]
fn maj_tenu_le_glisser_reste_sur_son_axe() {
    for (glisse, attendu) in [
        ((120.0, 30.0), (120.0, 0.0)),
        ((25.0, -140.0), (0.0, -140.0)),
    ] {
        let mut app = app();
        app.ui.smart_align = true;
        with_image(&mut app, "I1", 0.0, 0.0);
        // Deux voisines à cinq unités de l'alignement sur l'axe qu'on quitte (sous le seuil
        // de huit pixels) : l'aimant voudrait y ramener.
        with_image(&mut app, "V", 300.0, 5.0);
        with_image(&mut app, "W", 5.0, 300.0);
        press_on(&mut app, "I1");
        app.modifiers = ModifiersState::SHIFT;
        en_biais(&mut app, glisse);
        release(&mut app);
        app.modifiers = ModifiersState::empty();
        let (x, y) = centre(&app, "I1");
        // Au pixel près sur l'axe gardé ; exactement immobile sur l'autre.
        let pres = (x - attendu.0).abs() < 1.0 && (y - attendu.1).abs() < 1.0;
        let immobile = if attendu.1 == 0.0 { y == 0.0 } else { x == 0.0 };
        assert!(
            pres && immobile,
            "{glisse:?} → ({x}, {y}), attendu {attendu:?}"
        );
    }
}

#[test]
fn sans_maj_il_suit_la_main() {
    let mut app = app();
    app.ui.smart_align = false;
    with_image(&mut app, "I1", 0.0, 0.0);
    press_on(&mut app, "I1");
    en_biais(&mut app, (120.0, 30.0));
    release(&mut app);
    let (x, y) = centre(&app, "I1");
    assert!(
        (x - 120.0).abs() < 1.0 && (y - 30.0).abs() < 1.0,
        "({x}, {y})"
    );
}

/// `Maj` tenu **dès l'appui** ne glisse plus : c'est le rectangle qui ajoute (🐞 121, `racc-121`,
/// sa décision du 15/12) — l'axe se prend en pressant `Maj` en route (`bug_121_tests`).
#[test]
fn maj_tenu_des_l_appui_ne_glisse_plus() {
    let mut app = app();
    app.ui.smart_align = false;
    with_image(&mut app, "I1", 0.0, 0.0);
    app.modifiers = ModifiersState::SHIFT;
    press_on(&mut app, "I1");
    en_biais(&mut app, (120.0, 30.0));
    release(&mut app);
    app.modifiers = ModifiersState::empty();
    assert_eq!(centre(&app, "I1"), (0.0, 0.0));
}
