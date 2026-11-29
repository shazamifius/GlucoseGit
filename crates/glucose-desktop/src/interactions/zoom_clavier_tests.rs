//! Les épreuves du zoom au clavier (fiche 222) : par les vraies touches, jusqu'au repos de la vue.

use super::*;
use crate::commandes::Commande;
use winit::event::ElementState;
use winit::keyboard::{Key, ModifiersState, SmolStr};

/// Une application au tableau vide, la vue à l'échelle ½ hors de l'origine, le curseur posé loin
/// du coin : le clavier zoome autour de lui (l'ancre de la molette).
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    let tableau = app.store.project.active_board_id.clone();
    app.store.set_viewport(&tableau, depart());
    app.curseur_vu = true;
    app.mouse_pos = (310.0, 170.0);
    image(&mut app);
    app
}

fn depart() -> Viewport {
    Viewport {
        x: 40.0,
        y: 30.0,
        scale: 0.5,
    }
}

fn image(app: &mut GlucoseApp) {
    let periode = std::time::Duration::from_micros(4_167);
    app.horloge.accorder(periode);
    let t = app
        .horloge
        .derniere_presentation()
        .unwrap_or_else(std::time::Instant::now);
    app.horloge.presentee(t + periode, true);
    app.appliquer_l_elan(800, 600);
}

fn jusqu_au_repos(app: &mut GlucoseApp) {
    for _ in 0..2_000 {
        image(app);
        if !app.elan.bouge() && !app.vol.en_cours() {
            image(app);
            return;
        }
    }
    panic!("la vue ne s'arrête pas");
}

/// `Ctrl` et ce caractère, par le chemin des raccourcis ; vrai si l'accord désigne une commande.
fn ctrl(app: &mut GlucoseApp, c: &str) -> bool {
    app.modifiers = ModifiersState::CONTROL;
    let touche = Key::Character(SmolStr::new(c));
    let pris = !app.commandes_de(&touche).is_empty();
    app.handle_shortcut_input(&touche, ElementState::Pressed);
    app.modifiers = ModifiersState::empty();
    jusqu_au_repos(app);
    pris
}

/// Le point du monde sous ce point de l'écran.
fn sous(app: &GlucoseApp, (x, y): (f64, f64)) -> (f64, f64) {
    let v = app.store.viewport();
    ((x - v.x) / v.scale, (y - v.y) / v.scale)
}

fn proche(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9 * a.abs().max(1.0)
}

/// **Un appui vaut un cran de molette**, autour de l'ancre de la molette : le point du monde qui
/// s'y trouve ne bouge pas ; trois appuis doublent, trois autres rendent l'échelle d'avant.
#[test]
fn zoom_clavier_un_appui_vaut_un_cran_de_molette() {
    let mut app = app();
    let ancre = app.ancre_du_zoom();
    let avant = sous(&app, ancre);
    assert!(ctrl(&mut app, "="));
    let apres = app.store.viewport().scale;
    assert!(proche(apres, 0.5 * 2f64.powf(OCTAVES_PAR_CRAN)), "{apres}");
    let ici = sous(&app, ancre);
    assert!(
        proche(ici.0, avant.0) && proche(ici.1, avant.1),
        "{ici:?} {avant:?}"
    );
    assert!(ctrl(&mut app, "+"), "Ctrl++");
    assert!(ctrl(&mut app, "="), "Ctrl+=");
    assert!(
        proche(app.store.viewport().scale, 1.0),
        "trois appuis doublent"
    );
    assert!(ctrl(&mut app, "-"), "Ctrl+-");
    assert!(ctrl(&mut app, ")"), "Ctrl+)");
    assert!(ctrl(&mut app, "-"), "Ctrl+-");
    assert!(
        proche(app.store.viewport().scale, 0.5),
        "trois autres la rendent"
    );
}

/// **`Ctrl+0` : 100 %** — un pixel du monde pour un pixel logique de l'écran —, autour de l'ancre.
#[test]
fn zoom_clavier_ctrl_0_rend_cent_pour_cent() {
    let mut app = app();
    let ancre = app.ancre_du_zoom();
    let avant = sous(&app, ancre);
    assert!(ctrl(&mut app, "0"));
    assert!(proche(app.zoom_logique(), 1.0), "{}", app.zoom_logique());
    let ici = sous(&app, ancre);
    assert!(
        proche(ici.0, avant.0) && proche(ici.1, avant.1),
        "{ici:?} {avant:?}"
    );
}

/// **`Alt+Z` défait un zoom au clavier**, comme un tour de molette (RETOUR-2) et un vol.
#[test]
fn zoom_clavier_alt_z_le_defait() {
    for c in ["=", "0"] {
        let mut app = app();
        assert!(ctrl(&mut app, c), "{c}");
        assert_ne!(app.store.viewport(), depart(), "{c} a zoomé");
        assert!(app.executer(Commande::VuePrecedente), "{c}");
        assert_eq!(app.store.viewport(), depart(), "{c}");
    }
}

/// **Au bout de l'échelle, ou déjà à 100 %, rien ne s'offre** : la palette ne propose pas un zoom
/// qui ne ferait rien, et l'accord n'en joue aucun.
#[test]
fn zoom_clavier_rien_d_offert_qui_ne_ferait_rien() {
    let mut app = app();
    assert!(ctrl(&mut app, "0"));
    assert!(!app.s_applique(Commande::ZoomCent), "déjà à 100 %");
    let tableau = app.store.project.active_board_id.clone();
    let (min, max) = crate::interactions::pan_zoom::WHEEL_SCALE_RANGE;
    for (echelle, bloque, libre) in [
        (max, Commande::Zoomer, Commande::Dezoomer),
        (min, Commande::Dezoomer, Commande::Zoomer),
    ] {
        let vue = Viewport {
            scale: echelle,
            ..depart()
        };
        app.store.set_viewport(&tableau, vue);
        assert!(!app.s_applique(bloque), "{bloque:?} à {echelle}");
        assert!(app.s_applique(libre), "{libre:?} à {echelle}");
    }
}
