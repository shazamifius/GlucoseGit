//! **🐞 121 — `Maj` et `Ctrl` tenus à l'appui sélectionnent toujours, comme Blender** (sa demande
//! du 15/12, `text-ueph-3477` ; ses gestes décidés dans `racc-121`). `Maj` ajoute, `Ctrl` retire ;
//! parti d'un nœud ou du vide, rien ne bouge. Ce que la règle garde : `Maj` pressé **pendant** un
//! glisser donne l'axe, `Ctrl`+clic ouvre un lien et suit une flèche (`suivre/tests.rs`), le clic
//! du milieu refait la fenêtre des liens (`fenetre/tests.rs`).

use super::tests::{app, image_x, press_on, release, render, with_image};
use crate::app::GlucoseApp;
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;
use winit::keyboard::ModifiersState;

/// Trois images côte à côte (`a`, `b`, `c`, de gauche à droite), `choisies` déjà sélectionnées.
fn trois_images(choisies: &[&str]) -> GlucoseApp {
    let mut app = app();
    with_image(&mut app, "a", -300.0, 0.0);
    with_image(&mut app, "b", 0.0, 0.0);
    with_image(&mut app, "c", 300.0, 0.0);
    app.store.selected_image_ids = choisies.iter().map(|s| s.to_string()).collect();
    app
}

/// La main va de `(dx, dy)` pixels en dix pas, bouton tenu.
fn vers(app: &mut GlucoseApp, dx: f64, dy: f64) {
    let (x0, y0) = app.mouse_pos;
    for i in 1..=10 {
        let t = f64::from(i) / 10.0;
        app.handle_cursor_moved(PhysicalPosition::new(x0 + dx * t, y0 + dy * t));
    }
}

fn choisies(app: &GlucoseApp) -> Vec<String> {
    let mut ids = app.store.selected_image_ids.to_vec();
    ids.sort();
    ids
}

fn positions(app: &GlucoseApp) -> [f64; 3] {
    ["a", "b", "c"].map(|id| image_x(app, id))
}

/// Appuie avec `touches`, et les relâche avant le bouton (comme une main pressée).
fn appuyer_avec(app: &mut GlucoseApp, id: &str, touches: ModifiersState) {
    app.modifiers = touches;
    press_on(app, id);
}

/// **`Maj` tenu à l'appui sur un nœud, puis glisser : un rectangle qui ajoute.** Rien ne bouge.
/// Avant : le nœud rejoignait la sélection et tout glissait.
#[test]
fn bug_121_maj_glisser_depuis_un_noeud_trace_un_rectangle_qui_ajoute() {
    let mut app = trois_images(&["a"]);
    let avant = positions(&app);
    appuyer_avec(&mut app, "b", ModifiersState::SHIFT);
    vers(&mut app, 320.0, 30.0);
    release(&mut app);
    assert_eq!(positions(&app), avant, "rien n'a bougé");
    assert_eq!(
        choisies(&app),
        ["a", "b", "c"],
        "le rectangle a ajouté b et c"
    );
}

/// **`Ctrl` tenu à l'appui sur un nœud choisi, puis glisser : un rectangle qui retire.** Avant :
/// toute la sélection glissait (ou partait vers une autre fenêtre).
#[test]
fn bug_121_ctrl_glisser_depuis_un_noeud_trace_un_rectangle_qui_retire() {
    let mut app = trois_images(&["a", "b", "c"]);
    let avant = positions(&app);
    appuyer_avec(&mut app, "b", ModifiersState::CONTROL);
    vers(&mut app, 320.0, 30.0);
    release(&mut app);
    assert_eq!(positions(&app), avant, "rien n'a bougé");
    assert_eq!(choisies(&app), ["a"], "le rectangle a retiré b et c");
}

/// **`Maj`+clic sur un membre le garde** : `Maj` n'ajoute que — avant, il le retirait (🐞 105).
/// Et sur un nœud hors de la sélection, il l'y ajoute.
#[test]
fn bug_121_maj_clic_ajoute_seulement() {
    let mut app = trois_images(&["a", "b"]);
    appuyer_avec(&mut app, "b", ModifiersState::SHIFT);
    release(&mut app);
    assert_eq!(choisies(&app), ["a", "b"], "b reste");
    appuyer_avec(&mut app, "c", ModifiersState::SHIFT);
    release(&mut app);
    assert_eq!(choisies(&app), ["a", "b", "c"], "c s'ajoute");
}

/// **`Ctrl`+clic sur un membre le retire** ; sur un nœud hors de la sélection, rien. Avant, il
/// ramenait la sélection au nœud cliqué.
#[test]
fn bug_121_ctrl_clic_retire_seulement() {
    let mut app = trois_images(&["a", "b"]);
    appuyer_avec(&mut app, "b", ModifiersState::CONTROL);
    release(&mut app);
    assert_eq!(choisies(&app), ["a"], "b sort");
    appuyer_avec(&mut app, "c", ModifiersState::CONTROL);
    release(&mut app);
    assert_eq!(choisies(&app), ["a"], "c n'entre pas");
}

/// **Dans le vide aussi** : `Maj`+rectangle ajoute, `Maj`+clic ne vide rien, `Ctrl`+rectangle
/// retire. Avant, l'appui dans le vide vidait la sélection, quelle que soit la touche.
#[test]
fn bug_121_dans_le_vide_le_rectangle_suit_la_touche() {
    let vide = |app: &mut GlucoseApp, touches| {
        app.modifiers = touches;
        // Au-dessus de `c` (de 200 à 400 en x, de -50 à 50 en y), à l'écran.
        app.handle_cursor_moved(PhysicalPosition::new(400.0 + 250.0, 300.0 - 120.0));
        app.handle_mouse_down(MouseButton::Left, 1440.0, 900.0);
    };
    let mut app = trois_images(&["a"]);
    vide(&mut app, ModifiersState::SHIFT);
    release(&mut app);
    assert_eq!(choisies(&app), ["a"], "Maj+clic dans le vide ne vide rien");
    vide(&mut app, ModifiersState::SHIFT);
    vers(&mut app, 50.0, 150.0);
    release(&mut app);
    assert_eq!(choisies(&app), ["a", "c"], "Maj+rectangle ajoute c");
    vide(&mut app, ModifiersState::CONTROL);
    vers(&mut app, 50.0, 150.0);
    release(&mut app);
    assert_eq!(choisies(&app), ["a"], "Ctrl+rectangle retire c");
}

/// **L'axe, gardé** : un glisser parti sans touche, puis `Maj` pressé en route, ne suit plus que
/// l'axe où la main va le plus (fiche 228). La sélection reste, aucun rectangle.
#[test]
fn bug_121_maj_presse_pendant_un_glisser_garde_l_axe() {
    let mut app = trois_images(&["b"]);
    let y = |app: &GlucoseApp| app.store.active_board().expect("tableau").images[1].y;
    let y0 = y(&app);
    appuyer_avec(&mut app, "b", ModifiersState::empty());
    vers(&mut app, 20.0, 0.0);
    app.modifiers = ModifiersState::SHIFT;
    vers(&mut app, 100.0, 40.0);
    release(&mut app);
    app.modifiers = ModifiersState::empty();
    assert!(app.selection_box.is_none(), "aucun rectangle");
    assert_eq!(choisies(&app), ["b"]);
    assert!((image_x(&app, "b") - 120.0).abs() < 1.0, "b a suivi en x");
    assert_eq!(y(&app), y0, "et pas en y : l'axe");
}

/// **`Ctrl`+clic sur un lien l'ouvre, et ne retire rien** : la cible dit le sens (`racc-121`).
#[test]
fn bug_121_ctrl_clic_sur_un_lien_l_ouvre_sans_retirer() {
    use crate::interactions::links::tests::pages_ouvertes;
    use crate::interactions::resize::tests::text_card;
    let mut app = app();
    let tableau = app.store.project.active_board_id.clone();
    let lien = "voir [ici](https://exemple.fr/121) maintenant";
    app.store
        .add_annotation(&tableau, text_card("l", 0.0, 0.0, 300.0, lien));
    render(&mut app);
    app.store.select_annotation("l".into(), false);
    let y = 300.0 + 12.0;
    let x = (400..700)
        .map(f64::from)
        .find(|&x| app.link_under((x, y)).is_some())
        .expect("un point du lien");
    app.modifiers = ModifiersState::CONTROL;
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
    app.handle_mouse_down(MouseButton::Left, 1440.0, 900.0);
    release(&mut app);
    assert_eq!(pages_ouvertes(), ["https://exemple.fr/121"]);
    assert_eq!(
        app.store.selected_annotation_ids.to_vec(),
        ["l"],
        "rien retiré"
    );
}

/// **Deux `Ctrl`+clics au même endroit ne fouillent pas la pile** : sur deux nœuds empilés, le
/// second, après la fenêtre du double-clic, faisait descendre le cycle (PICK-1), qui choisissait le
/// nœud du dessous à la place de tout.
#[test]
fn bug_121_ctrl_clic_repete_ne_fouille_pas_la_pile() {
    let mut app = trois_images(&[]);
    // `d` posé sur `b`, au même centre : au-dessus de lui.
    with_image(&mut app, "d", 0.0, 0.0);
    app.store.selected_image_ids = ["a", "b", "d"].iter().map(|s| s.to_string()).collect();
    for _ in 0..2 {
        appuyer_avec(&mut app, "b", ModifiersState::CONTROL);
        release(&mut app);
        // Le clic d'avant recule d'une demi-seconde : après le double-clic, dans le cycle.
        if let Some(c) = app.pick_cycle.as_mut() {
            c.t -= 500;
        }
        if let Some(l) = app.last_click.as_mut() {
            l.at_ms -= 500;
        }
    }
    assert_eq!(
        choisies(&app),
        ["a", "b"],
        "d retiré, et rien d'autre ne change"
    );
}

/// **`Maj`+clic sur un dossier l'ajoute** (DOSSIER-2) : la sélection d'avant reste.
#[test]
fn bug_121_maj_clic_ajoute_un_dossier() {
    let mut app = trois_images(&[]);
    app.ui.active_tool = crate::ui::ActiveTool::Folder;
    app.handle_cursor_moved(PhysicalPosition::new(400.0 + 600.0, 300.0 + 200.0));
    app.handle_mouse_down(MouseButton::Left, 1440.0, 900.0);
    release(&mut app);
    app.ui.active_tool = crate::ui::ActiveTool::Select;
    render(&mut app);
    let f = app
        .store
        .active_board()
        .and_then(|b| b.folders.last())
        .cloned()
        .expect("le dossier");
    app.store.clear_selection();
    app.store.select_image("a".into(), false);
    let vue = app.store.viewport();
    let (x, y) = crate::canvas::world_to_screen(f.x + f.width / 2.0, f.y + f.height / 2.0, &vue);
    app.modifiers = ModifiersState::SHIFT;
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
    app.handle_mouse_down(MouseButton::Left, 1440.0, 900.0);
    release(&mut app);
    assert_eq!(choisies(&app), ["a"], "a reste");
    assert_eq!(
        app.store.selected_folder_ids.to_vec(),
        [f.id],
        "le dossier s'ajoute"
    );
}
