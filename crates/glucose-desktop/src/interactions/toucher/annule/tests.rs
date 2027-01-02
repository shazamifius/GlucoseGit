//! 🐞 518 : le même geste, levé puis annulé. Levé, il change le document ; annulé, rien n'a bougé.

use super::super::tests::{app, centre_de, doigt, echeance_atteinte};
use crate::app::GlucoseApp;
use crate::ui::question::Reponse;
use crate::ui::ActiveTool;
use glucose_core::types::{Annotation, BoardImage};
use winit::event::TouchPhase::{self, Cancelled, Ended, Moved, Started};

/// Une image au milieu, une flèche choisie plus bas, et l'outil en main.
fn scene(outil: ActiveTool) -> GlucoseApp {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let image = BoardImage::new("a", 0.0, 0.0, 100.0, 100.0);
    app.store.add_image(&board, image);
    let fleche = Annotation::arrow("f", 0.0, 150.0, 120.0, 150.0);
    app.store.add_annotation(&board, fleche);
    app.store.clear_selection();
    app.ui.active_tool = outil;
    app
}

/// Ce qui compte : le document sans sa caméra, et ce que `Ctrl+Z` pourrait défaire.
fn etat(app: &GlucoseApp) -> (String, usize) {
    let b = app.store.active_board().expect("un tableau");
    let contenu = format!("{:?} {:?} {:?}", b.images, b.annotations, b.folders);
    (contenu, app.store.undo_depth())
}

/// D'où part le doigt, en unités du monde, l'outil en main, et ce qui est choisi d'avance.
type Geste = (&'static str, (f64, f64), ActiveTool, Option<&'static str>);

const GESTES: [Geste; 5] = [
    ("glisser un nœud", (0.0, 0.0), ActiveTool::Select, Some("a")),
    ("tirer un coin", (50.0, 50.0), ActiveTool::Select, Some("a")),
    (
        "tirer un bout",
        (120.0, 150.0),
        ActiveTool::Select,
        Some("f"),
    ),
    ("tracer une flèche", (200.0, 40.0), ActiveTool::Arrow, None),
    (
        "tracer une membrane",
        (200.0, 40.0),
        ActiveTool::Membrane,
        None,
    ),
];

fn jouer(app: &mut GlucoseApp, depart: (f64, f64)) {
    let (x, y) = app.store.viewport().vers_l_ecran(depart);
    for (phase, d) in [(Started, 0.0), (Moved, 40.0), (Moved, 90.0)] {
        doigt(app, 1, phase, (x + d, y + d));
    }
}

/// Aucune main ne tient plus rien.
fn rien_en_main(app: &GlucoseApp, quoi: &str) {
    assert!(!app.un_doigt_est_pose() && !app.boutons.gauche, "{quoi}");
    assert!(!app.is_dragging_item && !app.is_panning, "{quoi}");
    assert!(app.resize_session.is_none() && app.bend_session.is_none());
    assert!(app.draw_session.is_none() && app.selection_box.is_none());
    assert_eq!(app.ui.context_menu_at, None, "{quoi} : aucun menu");
}

#[test]
fn bug_518_un_geste_annule_ne_fait_rien() {
    type Fin = fn(&mut GlucoseApp);
    let annules: [(&str, Fin); 2] = [
        ("annulé", |app| doigt(app, 1, Cancelled, (0.0, 0.0))),
        // Glucose passe derrière sans que le doigt ait été annulé.
        ("passé derrière", GlucoseApp::oublier_les_doigts),
    ];
    for (quoi, depart, outil, choisi) in GESTES {
        let prete = || {
            let mut app = scene(outil);
            match choisi {
                Some("a") => app.store.select_image("a".into(), false),
                Some(id) => app.store.select_annotation(id.into(), false),
                None => {}
            }
            // Les poignées se lisent dans l'index, et l'index se fait en dessinant.
            crate::interactions::resize::tests::render_frame(&mut app);
            app
        };
        let mut app = prete();
        let avant = etat(&app);
        jouer(&mut app, depart);
        assert_eq!(
            app.resize_session.is_some(),
            quoi == "tirer un coin",
            "{quoi} : le coin se tire, il ne glisse pas la photo"
        );
        doigt(&mut app, 1, Ended, (0.0, 0.0));
        assert_ne!(etat(&app), avant, "{quoi}, levé, change le document");
        for (comment, fin) in annules {
            let mut app = prete();
            jouer(&mut app, depart);
            fin(&mut app);
            assert_eq!(etat(&app), avant, "{quoi}, {comment}");
            rien_en_main(&app, quoi);
            // Et la main d'après se sert de Glucose comme si de rien n'était : choisie, la photo la suit.
            app.ui.active_tool = ActiveTool::Select;
            app.store.clear_selection();
            app.store.select_image("a".into(), false);
            let pas = app.store.undo_depth();
            jouer(&mut app, (0.0, 0.0));
            doigt(&mut app, 1, Ended, (0.0, 0.0));
            assert_eq!(
                app.store.undo_depth(),
                pas + 1,
                "{quoi}, {comment}, puis glisser"
            );
        }
    }
}

/// L'appui long a pris, puis le système reprend le doigt : ni menu, ni rectangle qui choisit.
#[test]
fn bug_518_un_appui_long_annule_n_ouvre_rien() {
    for glisse in [false, true] {
        let mut app = scene(ActiveTool::Select);
        let ici = app.store.viewport().vers_l_ecran((-90.0, -90.0));
        doigt(&mut app, 1, Started, ici);
        echeance_atteinte(&mut app);
        app.attente_de_l_appui();
        assert!(app.toucher.pris.is_some());
        if glisse {
            doigt(&mut app, 1, Moved, (ici.0 + 200.0, ici.1 + 200.0));
            assert!(app.selection_box.is_some());
        }
        doigt(&mut app, 1, Cancelled, ici);
        rien_en_main(&app, "l'appui long");
        assert_eq!(app.store.compte_de_la_selection(), 0);
    }
}

#[test]
fn bug_518_un_appui_annule_ne_repond_pas() {
    let mut app = app();
    app.nouveau_document();
    let creer = centre_de(&app, Reponse::Oui);
    doigt(&mut app, 1, Started, creer);
    doigt(&mut app, 1, Cancelled, creer);
    assert!(app.ui.question.is_some(), "elle attend toujours");
    // Un doigt venu d'ailleurs, levé dessus, ne trouve pas l'appui d'avant.
    doigt(&mut app, 1, Started, (5.0, 5.0));
    doigt(&mut app, 1, Ended, creer);
    assert!(app.ui.question.is_some());
}

/// Deux doigts annulés ne sont pas un toucher à deux doigts : rien ne s'annule.
#[test]
fn bug_518_deux_doigts_annules_ne_defont_rien() {
    let mut app = scene(ActiveTool::Select);
    let avant = etat(&app);
    let ici = [(900.0, 500.0), (960.0, 500.0)];
    let deux = |app: &mut GlucoseApp, phase: TouchPhase| {
        doigt(app, 1, phase, ici[0]);
        doigt(app, 2, phase, ici[1]);
    };
    deux(&mut app, Started);
    deux(&mut app, Cancelled);
    assert_eq!(etat(&app), avant);
    deux(&mut app, Started);
    deux(&mut app, Ended);
    assert_ne!(etat(&app), avant, "levés, ils annulent");
}

/// Tenir la bande du haut n'ouvre pas le menu du canevas ; et un second doigt sur elle ne presse pas ses icônes.
#[test]
fn bug_518_la_bande_du_haut_n_est_pas_le_canevas() {
    let mut app = scene(ActiveTool::Select);
    let bande = f64::from(app.ui.header_height()) / 2.0;
    for i in 0..60 {
        let ici = (10.0 + 20.0 * f64::from(i), bande);
        let mut app = scene(ActiveTool::Select);
        doigt(&mut app, 1, Started, ici);
        echeance_atteinte(&mut app);
        app.attente_de_l_appui();
        doigt(&mut app, 1, Ended, ici);
        assert_eq!(app.ui.context_menu_at, None, "à {ici:?}");
    }
    // L'image passe sous la bande.
    let vue = app.store.viewport();
    let (_, y) = vue.vers_le_monde((0.0, bande));
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images[0].y = y;
        b.images[0].width = 4_000.0;
    }
    app.store.bump_version();
    let tenu = vue.vers_l_ecran((60.0, 150.0));
    doigt(&mut app, 1, Started, tenu);
    echeance_atteinte(&mut app);
    app.attente_de_l_appui();
    let (outil, tiroirs) = (app.ui.active_tool, app.dock_manager.droite.clone());
    let avant = etat(&app);
    for i in 0..60 {
        let ici = (10.0 + 20.0 * f64::from(i), bande);
        doigt(&mut app, 2, Started, ici);
        doigt(&mut app, 2, Ended, ici);
        assert_eq!(app.ui.active_tool, outil, "à {ici:?}");
        assert_eq!(app.dock_manager.droite, tiroirs, "à {ici:?}");
        // Le nom de Glucose ouvre les réglages, et leur question prendrait tout ce qui suit.
        assert!(app.ui.question.is_none(), "à {ici:?}");
    }
    assert_eq!(etat(&app), avant);
    assert!(!app.store.selected_image_ids.contains(&"a".to_string()));
    assert_eq!(app.store.project.active_board_id, board);
}
