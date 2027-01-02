//! 🐞 64 (CHOIX-2, fiche 294) : la sélection se défait au clavier, et `Ctrl+Z` la rend.

use super::*;
use glucose_core::types::{Annotation, BoardImage};
use winit::event::ElementState;
use winit::keyboard::{Key, ModifiersState, SmolStr};

/// Deux images, rien de choisi, la main levée.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    for k in 0..2 {
        app.store.add_image(
            &board,
            BoardImage::new(format!("i{k}"), 0.0, 0.0, 10.0, 10.0),
        );
    }
    app.store.clear_selection();
    app.store.noter_les_choix(false);
    app
}

fn choisir(app: &mut GlucoseApp, id: &str) {
    app.store.select_image(id.into(), false);
    app.store.noter_les_choix(false);
}

fn ctrl(app: &mut GlucoseApp, lettre: &str) {
    app.modifiers = ModifiersState::CONTROL;
    app.handle_shortcut_input(&Key::Character(SmolStr::new(lettre)), ElementState::Pressed);
}

/// **🐞 105 : après une ouverture, la pile du document est vide** — et `Ctrl+Z` doit encore rendre
/// la sélection d'avant : la commande ne regardait que la pile, et ne s'appliquait pas.
#[test]
fn ctrl_z_rend_la_selection_meme_quand_la_pile_du_document_est_vide() {
    let mut app = app();
    app.store.journal.clear();
    app.store.noter_les_choix(false);
    choisir(&mut app, "i0");
    choisir(&mut app, "i1");
    assert!(!app.store.can_undo(), "rien à défaire dans le document");
    ctrl(&mut app, "z");
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i0"]);
    ctrl(&mut app, "y");
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i1"]);
}

#[test]
fn echap_lache_la_selection_et_ctrl_z_la_rend() {
    let mut app = app();
    choisir(&mut app, "i0");
    app.escape_gesture();
    app.store.noter_les_choix(false);
    assert_eq!(app.store.compte_de_la_selection(), 0, "Échap lâche tout");
    ctrl(&mut app, "z");
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i0"]);
}

#[test]
fn ctrl_z_revient_a_la_selection_d_avant_puis_ctrl_y_la_refait() {
    let mut app = app();
    choisir(&mut app, "i0");
    choisir(&mut app, "i1");
    ctrl(&mut app, "z");
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i0"]);
    app.retablir();
    assert_eq!(app.store.selected_image_ids.to_vec(), ["i1"]);
}

fn annoncer(app: &mut GlucoseApp) {
    app.store.noter_les_choix(false);
}

fn textes(app: &GlucoseApp) -> Vec<String> {
    let b = app.store.active_board().expect("ici");
    let texte = |a: &Annotation| match a {
        Annotation::Text { text, .. } | Annotation::Sticky { text, .. } => Some(text.clone()),
        _ => None,
    };
    b.annotations.iter().filter_map(texte).collect()
}

/// **🐞 250, la scène** : entourer deux nœuds, chercher, cliquer deux fois. Il fallait cinq `Ctrl+Z` pour
/// que la membrane parte : un rend le choix perdu, le suivant la défait.
#[test]
fn ctrl_z_250_entourer_chercher_cliquer_puis_deux_ctrl_z() {
    let mut app = app();
    app.ui.active_tool = ActiveTool::Membrane;
    assert!(app.poser_le_contenant((-40.0, -40.0, 90.0, 90.0)));
    annoncer(&mut app);
    let membranes = |app: &GlucoseApp| {
        let b = app.store.active_board().expect("ici");
        let m = |a: &&Annotation| matches!(a, Annotation::Membrane { .. });
        b.annotations.iter().filter(m).count()
    };
    assert_eq!(membranes(&app), 1);
    // Chercher : le trouvé se choisit, la vue y va.
    app.store.clear_selection();
    choisir(&mut app, "i0");
    app.voler_vers_le_noeud("i0");
    // Cliquer dans le vide, sur un nœud, dans le vide encore.
    app.store.clear_selection();
    annoncer(&mut app);
    choisir(&mut app, "i1");
    app.store.clear_selection();
    annoncer(&mut app);
    ctrl(&mut app, "z");
    annoncer(&mut app);
    assert_eq!(
        app.store.selected_image_ids.to_vec(),
        ["i1"],
        "le choix perdu"
    );
    assert_eq!(membranes(&app), 1);
    ctrl(&mut app, "z");
    annoncer(&mut app);
    assert_eq!(membranes(&app), 0, "le second défait un vrai geste");
}

/// **Poser une note et l'écrire se défont ensemble** (🐞 250), et se refont ensemble ; aucun « Nouveau
/// texte » ne reste derrière, même si l'on défait avant d'avoir rien tapé.
#[test]
fn ctrl_z_250_poser_une_note_et_l_ecrire_est_un_seul_geste() {
    use crate::interactions::text_edit::keys::Command;
    for outil in [ActiveTool::Text, ActiveTool::Sticky] {
        for mots in ["Une ligne\nune autre\nune troisième", ""] {
            let mut app = app();
            let avant = (textes(&app), app.store.undo_depth());
            app.ui.active_tool = outil;
            assert!(app.place_with_tool(4000.0, 4000.0));
            annoncer(&mut app);
            for ligne in mots.split_inclusive('\n').filter(|l| !l.is_empty()) {
                app.apply_text_command(Command::Insert(ligne.into()), false);
            }
            if !mots.is_empty() {
                app.commit_editing();
            }
            annoncer(&mut app);
            ctrl(&mut app, "z");
            assert_eq!((textes(&app), app.store.undo_depth()), avant, "{mots:?}");
            if !mots.is_empty() {
                ctrl(&mut app, "y");
                assert!(textes(&app).contains(&mots.to_string()), "refaite, écrite");
            }
        }
    }
}

/// **Deux notes à la suite restent deux gestes.**
#[test]
fn ctrl_z_250_deux_notes_a_la_suite_restent_deux_gestes() {
    use crate::interactions::text_edit::keys::Command;
    let mut app = app();
    let avant = textes(&app).len();
    for k in 0..2 {
        app.ui.active_tool = ActiveTool::Text;
        assert!(app.place_with_tool(4000.0, 4000.0 + 500.0 * f64::from(k)));
        app.apply_text_command(Command::Insert("mot".into()), false);
        app.commit_editing();
    }
    app.annuler();
    // La première reste ; la carte d'accueil, qui comptait avant, lui a laissé la place (🐞 606).
    assert_eq!((avant, textes(&app)), (1, vec!["mot".to_string()]));
}
