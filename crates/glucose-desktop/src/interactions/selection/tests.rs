//! MEMB-SEL-1 — sélectionner dans une membrane (demande du 24/11).

use crate::app::GlucoseApp;
use glucose_core::types::{Annotation, Viewport};
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

const ECRAN: (f32, f32) = (1440.0, 900.0);

/// Une membrane « M » (0, 0, 1000 × 800) qui porte un texte « t » en (600, 500), vue à
/// l'échelle 1 depuis l'origine : un point de l'écran est le même point du monde.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    app.store
        .add_annotation(&board, Annotation::membrane("M", 0.0, 0.0, 1000.0, 800.0));
    app.store
        .add_annotation(&board, Annotation::text("t", 600.0, 500.0, "Eau"));
    app.store.clear_selection();
    app
}

fn glisser(app: &mut GlucoseApp, de: (f64, f64), a: (f64, f64)) {
    app.handle_cursor_moved(PhysicalPosition::new(de.0, de.1));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_cursor_moved(PhysicalPosition::new(
        (de.0 + a.0) / 2.0,
        (de.1 + a.1) / 2.0,
    ));
    app.handle_cursor_moved(PhysicalPosition::new(a.0, a.1));
    app.handle_mouse_up(MouseButton::Left);
}

fn choisis(app: &GlucoseApp) -> Vec<String> {
    app.store.selected_annotation_ids.iter().cloned().collect()
}

fn x_de_la_membrane(app: &GlucoseApp) -> f64 {
    let b = app.store.active_board().expect("un tableau");
    match b.annotations.iter().find(|a| a.id() == "M") {
        Some(Annotation::Membrane { x, .. }) => *x,
        _ => panic!("la membrane a disparu"),
    }
}

/// **Glisser dans le vide d'une membrane qu'on n'a pas choisie trace le rectangle** : il prend
/// le texte qu'il croise, pas la membrane dans laquelle il est tracé, et elle ne bouge pas.
#[test]
fn test_memb_sel_1_le_vide_d_une_membrane_trace_le_rectangle() {
    let mut app = app();
    glisser(&mut app, (500.0, 400.0), (700.0, 600.0));
    assert_eq!(choisis(&app), vec!["t".to_string()]);
    assert_eq!(x_de_la_membrane(&app), 0.0, "la membrane a bougé");
}

/// **Un clic sans bouger dans son vide la choisit** ; choisie, son vide la déplace.
#[test]
fn test_memb_sel_1_un_clic_la_choisit_puis_son_vide_la_deplace() {
    let mut app = app();
    glisser(&mut app, (300.0, 300.0), (300.0, 300.0));
    assert_eq!(choisis(&app), vec!["M".to_string()]);
    // Ailleurs dans son vide : au même endroit, ce serait un double-clic.
    glisser(&mut app, (350.0, 350.0), (450.0, 350.0));
    assert_eq!(x_de_la_membrane(&app), 100.0, "choisie, son vide la glisse");
}

/// **La pastille d'une flèche très courte la choisit** (fiche 146) : deux nœuds presque collés,
/// la flèche « réponse » entre eux — le trait se cache sous son étiquette, et un clic sur
/// l'étiquette, loin du trait, choisissait la membrane.
#[test]
fn test_parite_19_la_pastille_d_une_fleche_courte_la_choisit() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let mut fleche = Annotation::arrow("f", 300.0, 300.0, 300.0, 304.0);
    if let Annotation::Arrow { text, .. } = &mut fleche {
        *text = Some("une réponse bien courte".into());
    }
    app.store.add_annotation(&board, fleche);
    app.store.clear_selection();
    // À 40 px du trait : hors de sa bande (12 px), dans sa pastille.
    glisser(&mut app, (340.0, 302.0), (340.0, 302.0));
    assert_eq!(choisis(&app), vec!["f".to_string()]);
}

/// **Levée par son prédicat, la pastille reste visée** : le badge prend le milieu du trait, la
/// pastille monte de `LABEL_LIFT` — un clic sur elle, au-dessus de sa place d'origine, la choisit.
#[test]
fn test_parite_19_la_pastille_levee_par_le_predicat_la_choisit() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let mut fleche = Annotation::arrow("f", 300.0, 300.0, 300.0, 304.0);
    if let Annotation::Arrow {
        text, predicate, ..
    } = &mut fleche
    {
        *text = Some("une réponse bien courte".into());
        *predicate = Some(glucose_core::types::ArrowPredicate::Contredit);
    }
    app.store.add_annotation(&board, fleche);
    app.store.clear_selection();
    // 14 px plus haut que le milieu : dans la pastille levée, hors de celle qui ne l'est pas.
    glisser(&mut app, (340.0, 286.0), (340.0, 286.0));
    assert_eq!(choisis(&app), vec!["f".to_string()]);
}

/// **🐞 367 — un cadre tiré dans le vide d'une flèche ne la prend pas** : la boîte qui l'entoure est grande, son trait ne passe
/// pas là. Tiré sur son trait, il la prend, à la souris comme au doigt (le même geste finit les deux).
#[test]
fn fleche_367_un_cadre_ne_prend_que_ce_qu_il_touche() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &["M", "t"]);
    app.store
        .add_annotation(&board, Annotation::arrow("f", 100.0, 150.0, 1300.0, 800.0));
    for (id, x, y) in [("a", 900.0, 160.0), ("b", 1100.0, 260.0)] {
        app.store
            .add_annotation(&board, Annotation::text(id, x, y, "Eau"));
    }
    app.store.clear_selection();
    glisser(&mut app, (860.0, 130.0), (1400.0, 420.0));
    let choisis = |app: &GlucoseApp| app.store.selected_annotation_ids.to_vec();
    assert_eq!(choisis(&app), ["a", "b"], "pas la flèche");
    glisser(&mut app, (650.0, 430.0), (760.0, 520.0));
    assert_eq!(choisis(&app), ["f"], "sur son trait");
}

/// **Le cadre prend les flèches telles qu'elles sont à l'écran** : il ne cherche aucun détour. Le premier cadre tiré sur deux
/// mille flèches les cherchait tous, et l'image se figeait un dixième de seconde (fiche 592).
#[test]
fn fleche_367_un_cadre_ne_cherche_aucun_detour() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &["M", "t"]);
    app.store
        .add_annotation(&board, Annotation::arrow("f", 100.0, 150.0, 1300.0, 800.0));
    app.store
        .add_annotation(&board, Annotation::text("mur", 600.0, 420.0, "Eau"));
    app.une_image_sans_fenetre((1440, 900));
    // Le document change, et aucune image n'est encore passée : son détour est à refaire.
    app.store
        .update_annotation(&board, "f", |a| a.translate(1.0, 0.0));
    app.renderer.itineraires.perimer();
    app.start_selection_box(100.0, 130.0);
    app.update_selection_box(1310.0, 820.0);
    let cherches = app.renderer.itineraires.recherches();
    app.finish_selection_box();
    assert!(app.store.selected_annotation_ids.contains(&"f".to_string()));
    assert_eq!(app.renderer.itineraires.recherches(), cherches);
}
