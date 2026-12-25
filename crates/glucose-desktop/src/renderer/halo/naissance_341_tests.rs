//! **Ce qu'on pose dans une minimisée se voit sous le curseur, et sa lueur autour de lui**
//! (🐞 341) : à la vraie souris, pendant la frappe et après.

use crate::app::GlucoseApp;
use crate::renderer::cadrage::Cadrage;
use crate::ui::ActiveTool;
use glucose_core::geometry::Rect;
use glucose_core::membrane_space::MARGE_DE_MEMBRANE as P;
use glucose_core::types::{Annotation, MembraneMode, Viewport};
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

const ECRAN: (u32, u32) = (1000, 700);

/// Une minimisée de 400 × 400 utiles en (100, 200), son contenu jusqu'à 800 : k = 1/2.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    app.ui.smart_align = false;
    let b = app.store.active_board_mut().expect("un tableau");
    b.images.clear();
    b.annotations.clear();
    let mut m = Annotation::membrane("m", 100.0 - P, 200.0 - P, 400.0 + 2.0 * P, 400.0 + 2.0 * P);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    let mut fond = Annotation::membrane("fond", 800.0, 900.0, 100.0, 100.0);
    fond.set_membrane_id(Some("m".into()));
    b.annotations.extend([m, fond]);
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    app
}

fn cliquer(app: &mut GlucoseApp, outil: ActiveTool, (x, y): (f64, f64)) {
    app.ui.active_tool = outil;
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0 as f32, ECRAN.1 as f32);
    app.handle_mouse_up(MouseButton::Left);
}

/// Où se voit le dernier nœud posé.
fn vue_du_neuf(app: &mut GlucoseApp) -> (String, Rect) {
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let b = app.store.active_board().expect("un tableau");
    let a = b.annotations.last().expect("un nœud posé");
    let r = a.rect().expect("une boîte");
    assert_eq!(a.membrane_id(), Some("m"), "il naît dans la minimisée");
    (a.id().to_string(), app.renderer.reduites.montree(a.id(), r))
}

/// **La seule lueur que la carte graphique découpe pour le nœud neuf est autour de lui** : aucune
/// n'est taillée ailleurs que sur un nœud qu'on voit.
fn sa_lueur_l_entoure(app: &mut GlucoseApp, vue: Rect, quand: &str) {
    let (_, lueurs) = super::tests::rendus_de_l_application(app);
    let trous: Vec<[f32; 4]> = (lueurs.iter())
        .map(|l| l.carte)
        .filter(|c| c[2] > c[0])
        .collect();
    let coin = (vue.left as f32, vue.top as f32);
    let sien = |c: &&[f32; 4]| (c[0] - coin.0).abs() < 1.0 && (c[1] - coin.1).abs() < 1.0;
    let siens: Vec<_> = trous.iter().filter(sien).collect();
    assert_eq!(
        siens.len(),
        1,
        "{quand} : une lueur, autour de {vue:?} : {trous:?}"
    );
    let large = siens[0][2] - siens[0][0];
    assert!(
        (large - vue.width as f32).abs() < 1.5,
        "{quand} : sa largeur, {large} pour {vue:?}"
    );
    assert_eq!(trous.len(), 1, "{quand} : aucune lueur seule : {trous:?}");
}

#[test]
fn bug_341_un_texte_et_sa_lueur_naissent_sous_le_curseur() {
    use crate::interactions::text_edit::keys::Command;
    let mut app = app();
    cliquer(&mut app, ActiveTool::Text, (180.0, 260.0));
    let (neuf, vue) = vue_du_neuf(&mut app);
    assert!(
        (vue.left - 180.0).abs() < 0.5 && (vue.top - 260.0).abs() < 0.5,
        "{vue:?}"
    );
    assert!(app.editing_session.is_some(), "on y écrit");
    for c in "un mot".chars() {
        app.apply_text_command(Command::Insert(c.to_string()), false);
    }
    let (id, vive) = vue_du_neuf(&mut app);
    assert_eq!(id, neuf);
    sa_lueur_l_entoure(&mut app, vive, "pendant la frappe");
    app.commit_editing();
    let (_, vue) = vue_du_neuf(&mut app);
    assert!(
        (vue.left - 180.0).abs() < 0.5 && (vue.top - 260.0).abs() < 0.5,
        "{vue:?}"
    );
    sa_lueur_l_entoure(&mut app, vue, "après");
    // Le même, récrit plus tard : sa lueur n'est pas en double.
    app.start_text_edit(id, "un mot".into());
    app.apply_text_command(Command::Insert(" de plus".into()), false);
    let (_, vue) = vue_du_neuf(&mut app);
    sa_lueur_l_entoure(&mut app, vue, "récrit");
}

/// **Un autre retire le texte où l'on écrit** : la carte neuve prend sa place dans la minimisée, et la vue
/// se pose sur un texte rendu là où il se voit.
#[test]
fn bug_341_un_texte_deloge_continue_a_sa_place() {
    use crate::interactions::text_edit::keys::Command;
    let mut app = app();
    cliquer(&mut app, ActiveTool::Text, (180.0, 260.0));
    let (ancien, _) = vue_du_neuf(&mut app);
    app.apply_text_command(Command::Insert("un mot".into()), false);
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &[ancien.as_str()]);
    app.suivre_la_saisie_delogee();
    let (neuf, vue) = vue_du_neuf(&mut app);
    assert_ne!(neuf, ancien, "aveugle : rien n'a été délogé");
    assert!(
        (vue.left - 180.0).abs() < 0.5 && (vue.top - 260.0).abs() < 0.5,
        "{vue:?}"
    );
    app.commit_editing();
    app.rendre_la_saisie(glucose_core::persist::histoire::Saisie {
        document: String::new(),
        tableau: board,
        annotation: neuf.clone(),
        texte: "un mot".into(),
        selection: glucose_core::text::Selection::at(0),
    });
    let (_, vue) = vue_du_neuf(&mut app);
    assert_eq!(app.vol.prendre_la_boite_a_poser(), Some(vue));
}

#[test]
fn bug_341_un_post_it_nait_sous_le_curseur() {
    let mut app = app();
    cliquer(&mut app, ActiveTool::Sticky, (180.0, 260.0));
    let (_, vue) = vue_du_neuf(&mut app);
    assert!(
        (vue.left - 180.0).abs() < 0.5 && (vue.top - 260.0).abs() < 0.5,
        "{vue:?}"
    );
}

/// Le fantôme montre ce que le clic posera : même coin, même taille.
#[test]
fn bug_341_le_fantome_a_la_taille_de_ce_qui_nait() {
    let mut app = app();
    app.ui.active_tool = ActiveTool::Sticky;
    let f = app
        .placement_aimante((180.0, 260.0))
        .expect("un fantôme")
        .rect;
    cliquer(&mut app, ActiveTool::Sticky, (180.0, 260.0));
    let (_, vue) = vue_du_neuf(&mut app);
    assert_eq!(
        (f.left, f.top, f.width, f.height),
        (vue.left, vue.top, vue.width, vue.height)
    );
}

/// Une membrane tracée dans la minimisée se voit là où la main l'a tracée.
#[test]
fn bug_341_une_membrane_tracee_reste_sous_la_main() {
    let mut app = app();
    app.ui.active_tool = ActiveTool::Membrane;
    app.handle_cursor_moved(PhysicalPosition::new(150.0, 250.0));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0 as f32, ECRAN.1 as f32);
    app.handle_cursor_moved(PhysicalPosition::new(250.0, 300.0));
    app.handle_cursor_moved(PhysicalPosition::new(350.0, 400.0));
    app.handle_mouse_up(MouseButton::Left);
    let (_, vue) = vue_du_neuf(&mut app);
    let ecarts = [
        vue.left - 150.0,
        vue.top - 250.0,
        vue.right() - 350.0,
        vue.bottom() - 400.0,
    ];
    assert!(ecarts.iter().all(|e| e.abs() < 0.5), "{vue:?}");
}

/// Un texte et une photo collés naissent sous le curseur.
#[test]
fn bug_341_un_collage_nait_sous_le_curseur() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.coller_un_texte(&board, (180.0, 260.0), "un texte collé");
    let (_, vue) = vue_du_neuf(&mut app);
    assert!(
        (vue.left - 180.0).abs() < 0.5 && (vue.top - 260.0).abs() < 0.5,
        "{vue:?}"
    );
    let id = app.poser_une_image_a(
        &board,
        "x".into(),
        (80.0, 60.0),
        (80.0, 60.0),
        (300.0, 400.0),
    );
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let r = app.store.image(&board, &id).expect("la photo").rect();
    let vue = app.renderer.reduites.montree(&id, r);
    assert_eq!(
        (vue.center().x, vue.center().y),
        (300.0, 400.0),
        "par son centre"
    );
}
