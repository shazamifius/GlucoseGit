//! **La carte d'accueil ne ment pas** (fiche 523) : chaque geste qu'elle écrit est joué ici, par la vraie souris, le
//! vrai clavier ou le vrai doigt, et la carte ne peut pas nommer une touche que le clavier n'a pas.

use super::bienvenue;
use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::ui::context_menu::{MenuAction, MenuRow};
use crate::ui::ActiveTool;
use glucose_core::types::Annotation;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, ElementState, MouseButton, MouseScrollDelta, Touch, TouchPhase};
use winit::keyboard::{Key, ModifiersState};

const ECRAN: (f32, f32) = (1280.0, 720.0);

/// Joue des images, comme la boucle : c'est le temps qui passe qui fait glisser la vue.
fn images(app: &mut GlucoseApp) {
    let periode = std::time::Duration::from_micros(4_167);
    app.horloge.accorder(periode);
    let presentee = app.horloge.derniere_presentation();
    let mut t = presentee.unwrap_or_else(std::time::Instant::now);
    for _ in 0..60 {
        t += periode;
        app.horloge.presentee(t, true);
        app.bouger_la_camera(1280, 720);
    }
}

/// Deux notes à relier et à entourer, la carte d'accueil retirée.
fn feuille() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &["welcome-card"]);
    app.store.set_viewport(&board, Default::default());
    for (id, x) in [("un", 300.0), ("deux", 900.0)] {
        app.store
            .add_annotation(&board, Annotation::sticky(id, x, 300.0, id));
    }
    app.store.clear_selection();
    app.store.journal.clear();
    app
}

fn annotation(app: &GlucoseApp, voulue: impl Fn(&Annotation) -> bool) -> Option<Annotation> {
    let b = app.store.active_board().expect("un tableau");
    b.annotations.iter().find(|a| voulue(a)).cloned()
}

fn relie(app: &GlucoseApp) -> bool {
    annotation(app, |a| {
        matches!(a, Annotation::Arrow { source_id: Some(s), target_id: Some(c), .. } if s == "un" && c == "deux")
    })
    .is_some()
}

/// Les deux notes sont dans une membrane.
fn entoure(app: &GlucoseApp) -> bool {
    let membrane = annotation(app, |a| matches!(a, Annotation::Membrane { .. }));
    let m = membrane.map(|m| m.id().to_string());
    let board = &app.store.project.active_board_id;
    let dans = |id| {
        let a = app.store.project.annotation(board, id);
        a.and_then(|a| a.membrane_id()).map(str::to_string)
    };
    m.is_some() && dans("un") == m && dans("deux") == m
}

fn ecrit(app: &GlucoseApp) -> bool {
    app.editing_session.is_some()
        && annotation(app, |a| matches!(a, Annotation::Text { .. })).is_some()
}

// ── La souris et le clavier ───────────────────────────────────────────────────

fn aller(app: &mut GlucoseApp, (x, y): (f64, f64)) {
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
}

fn glisser(app: &mut GlucoseApp, bouton: MouseButton, de: (f64, f64), a: (f64, f64)) {
    aller(app, de);
    app.handle_mouse_down(bouton, ECRAN.0, ECRAN.1);
    aller(app, ((de.0 + a.0) / 2.0, (de.1 + a.1) / 2.0));
    aller(app, a);
    app.handle_mouse_up(bouton);
}

/// La touche écrite sur la carte, telle que le clavier la dit.
fn taper(app: &mut GlucoseApp, commande: Commande) {
    let accord = (app.ui.clavier.accords_de(&commande.id()).into_iter().next())
        .expect("la carte nomme une touche")
        .dire();
    let carte = bienvenue(false);
    assert!(
        carte.contains(&format!("`{accord}`")),
        "{accord} n'est pas sur la carte"
    );
    let lettre = accord
        .strip_prefix(concat!(crate::commandes::dire::ctrl!(), "+"))
        .inspect(|_| {
            app.modifiers = ModifiersState::CONTROL;
        });
    let lettre = lettre.unwrap_or(&accord).to_lowercase();
    app.handle_shortcut_input(
        &Key::Character(lettre.as_str().into()),
        ElementState::Pressed,
    );
    app.modifiers = ModifiersState::empty();
}

#[test]
fn accueil_523_a_la_souris_chaque_geste_de_la_carte_marche() {
    let mut app = feuille();
    taper(&mut app, Commande::Outil(ActiveTool::Text));
    aller(&mut app, (600.0, 550.0));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_mouse_up(MouseButton::Left);
    assert!(ecrit(&app), "écrire");

    let mut app = feuille();
    taper(&mut app, Commande::Outil(ActiveTool::Arrow));
    for ici in [(360.0, 360.0), (960.0, 360.0)] {
        aller(&mut app, ici);
        app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
        app.handle_mouse_up(MouseButton::Left);
    }
    assert!(relie(&app), "relier");
    taper(&mut app, Commande::Annuler);
    assert!(!relie(&app), "revenir en arrière");

    taper(&mut app, Commande::Outil(ActiveTool::Membrane));
    glisser(&mut app, MouseButton::Left, (200.0, 200.0), (1240.0, 640.0));
    assert!(entoure(&app), "entourer");

    let avant = app.store.viewport();
    aller(&mut app, (640.0, 150.0));
    app.handle_mouse_wheel(MouseScrollDelta::LineDelta(0.0, 1.0));
    images(&mut app);
    assert!(app.store.viewport().scale > avant.scale, "la molette zoome");
    let avant = app.store.viewport();
    glisser(&mut app, MouseButton::Right, (640.0, 150.0), (740.0, 180.0));
    images(&mut app);
    assert!(app.store.viewport().x > avant.x, "le bouton droit glisse");
    assert_eq!(app.ui.context_menu_at, None);

    taper(&mut app, Commande::Chercher);
    assert!(app.ui.question.is_some(), "retrouver");
}

// ── Le doigt ──────────────────────────────────────────────────────────────────

fn doigt(app: &mut GlucoseApp, id: u64, phase: TouchPhase, (x, y): (f64, f64)) {
    app.toucher(&Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    });
}

fn toucher(app: &mut GlucoseApp, ici: (f64, f64)) {
    doigt(app, 1, TouchPhase::Started, ici);
    doigt(app, 1, TouchPhase::Ended, ici);
}

fn glisser_du_doigt(app: &mut GlucoseApp, de: (f64, f64), a: (f64, f64)) {
    doigt(app, 1, TouchPhase::Started, de);
    for k in 1..=4 {
        let t = f64::from(k) / 4.0;
        let ici = (de.0 + (a.0 - de.0) * t, de.1 + (a.1 - de.1) * t);
        doigt(app, 1, TouchPhase::Moved, ici);
    }
    doigt(app, 1, TouchPhase::Ended, a);
}

/// **Deux touchers dans le vide**, puis l'entrée du menu qui porte ces mots — ceux de la carte.
fn au_menu(app: &mut GlucoseApp, mots: &str, voulue: MenuAction) {
    assert!(
        bienvenue(true).contains(&format!("**{mots}**")),
        "{mots} n'est pas sur la carte"
    );
    app.last_click = None;
    toucher(app, (640.0, 560.0));
    toucher(app, (640.0, 560.0));
    let at = app.ui.context_menu_at.expect("le menu");
    let menu = crate::ui::context_menu::layout_context_menu(
        &app.store,
        (&app.renderer.typography, &app.ui),
        (at, None),
        ECRAN,
        app.ui.scale_factor,
        true,
    )
    .expect("ses entrées");
    let entree = menu.rows.iter().find_map(|r| match r {
        MenuRow::Item {
            action,
            label,
            rect,
            ..
        } if *action == voulue => Some((label.clone(), *rect)),
        _ => None,
    });
    let (label, (x, y, w, h)) = entree.expect("cette entrée");
    assert_eq!(label, mots);
    toucher(app, (f64::from(x + w / 2.0), f64::from(y + h / 2.0)));
}

#[test]
fn accueil_523_au_doigt_chaque_geste_de_la_carte_marche() {
    let mut app = feuille();
    au_menu(&mut app, "Écrire ici", MenuAction::Ecrire);
    assert!(ecrit(&app), "écrire");
    let texte = annotation(&app, |a| matches!(a, Annotation::Text { .. })).expect("le texte");
    let (x, y) = app.store.viewport().vers_l_ecran((texte.x(), texte.y()));
    assert!(
        (x - 640.0).abs() < 40.0 && (y - 560.0).abs() < 40.0,
        "là où le menu s'est ouvert : {x} {y}"
    );

    let mut app = feuille();
    au_menu(&mut app, "Relier deux blocs", MenuAction::Relier);
    toucher(&mut app, (360.0, 360.0));
    toucher(&mut app, (960.0, 360.0));
    assert!(relie(&app), "relier");
    for id in [10, 11] {
        doigt(
            &mut app,
            id,
            TouchPhase::Started,
            (200.0 + 12.0 * id as f64, 600.0),
        );
    }
    for id in [10, 11] {
        doigt(
            &mut app,
            id,
            TouchPhase::Ended,
            (200.0 + 12.0 * id as f64, 600.0),
        );
    }
    assert!(!relie(&app), "deux doigts touchés reviennent en arrière");

    au_menu(&mut app, "Entourer des blocs", MenuAction::Entourer);
    glisser_du_doigt(&mut app, (200.0, 200.0), (1240.0, 640.0));
    assert!(entoure(&app), "entourer");

    let mut app = feuille();
    let avant = app.store.viewport();
    glisser_du_doigt(&mut app, (640.0, 560.0), (740.0, 590.0));
    images(&mut app);
    assert!(app.store.viewport().x > avant.x, "un doigt glisse");
    let avant = app.store.viewport();
    doigt(&mut app, 1, TouchPhase::Started, (600.0, 560.0));
    doigt(&mut app, 2, TouchPhase::Started, (700.0, 560.0));
    doigt(&mut app, 1, TouchPhase::Moved, (550.0, 560.0));
    doigt(&mut app, 2, TouchPhase::Moved, (750.0, 560.0));
    images(&mut app);
    doigt(&mut app, 1, TouchPhase::Ended, (550.0, 560.0));
    doigt(&mut app, 2, TouchPhase::Ended, (750.0, 560.0));
    assert!(
        app.store.viewport().scale > avant.scale,
        "deux doigts zooment"
    );

    let mut app = feuille();
    au_menu(&mut app, "Chercher…", MenuAction::Chercher);
    assert!(app.ui.question.is_some(), "retrouver");
}

/// **« Tout se garde »** : les deux cartes finissent par là, et gardent leur titre ; aucune ne parle de l'autre main.
#[test]
fn accueil_523_les_deux_cartes_finissent_par_ce_qui_rassure() {
    for doigt in [false, true] {
        let carte = bienvenue(doigt);
        let titre = "# Bienvenue dans Glucose !\n\n";
        assert!(carte.starts_with(titre), "une ligne d'air sous le titre");
        assert!(carte.ends_with("Tout se garde au fur et à mesure."));
        assert_eq!(carte.contains("doigt"), doigt);
        assert_eq!(carte.contains("molette"), !doigt);
    }
}

/// Le clic droit dans le vide commence par ce qu'on vient y faire ; sur un nœud, il ne le propose pas.
#[test]
fn accueil_523_le_menu_du_vide_commence_par_ecrire_relier_entourer() {
    let mut app = feuille();
    let premieres = |app: &GlucoseApp| -> Vec<String> {
        let menu = crate::ui::context_menu::layout_context_menu(
            &app.store,
            (&app.renderer.typography, &app.ui),
            ((640.0, 560.0), None),
            ECRAN,
            1.0,
            false,
        );
        let rangees = menu.expect("le menu").rows;
        let mots = rangees.iter().filter_map(|r| match r {
            MenuRow::Item {
                label, shortcut, ..
            } => Some(format!("{label} {shortcut}")),
            MenuRow::Separator { .. } => None,
        });
        mots.take(3).collect()
    };
    assert_eq!(
        premieres(&app),
        [
            "Écrire ici T",
            "Relier deux blocs A",
            "Entourer des blocs M"
        ]
    );
    app.store.select_annotation("un".into(), false);
    // « Écrire » y ouvre ce nœud : rien ne s'y pose à côté.
    assert_eq!(premieres(&app)[0], "Écrire Entrée");
}

/// **Ouvrir la carte pour l'écrire, puis en sortir sans rien changer, la rend telle qu'elle était** : au doigt, elle
/// restait trop haute.
#[test]
fn accueil_523_en_sortir_sans_ecrire_rend_la_carte_telle_qu_elle_etait() {
    use crate::interactions::tools::text_card;
    let mut app = feuille();
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &["un", "deux"]);
    let r = &app.renderer;
    let carte = text_card(
        &r.typography,
        &r.math,
        "welcome-card",
        100.0,
        150.0,
        bienvenue(true),
    );
    app.store.add_annotation(&board, carte);
    app.store.clear_selection();
    let boite = |app: &GlucoseApp| {
        let carte = annotation(app, |a| a.id() == "welcome-card").expect("la carte");
        carte.rect().expect("sa boîte")
    };
    let avant = boite(&app);
    let dedans = (avant.left + 60.0, avant.top + 60.0);
    for tour in 0..2 {
        toucher(&mut app, dedans);
        toucher(&mut app, dedans);
        assert!(app.editing_session.is_some(), "deux touchers l'ouvrent");
        app.suivre_la_hauteur();
        toucher(&mut app, dedans);
        toucher(&mut app, dedans);
        app.suivre_la_hauteur();
        toucher(&mut app, (1200.0, 700.0));
        assert!(app.editing_session.is_none(), "toucher le vide en sort");
        assert_eq!(boite(&app), avant, "tour {tour}");
        // Le temps que deux touchers ne se comptent plus avec les suivants.
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
}
