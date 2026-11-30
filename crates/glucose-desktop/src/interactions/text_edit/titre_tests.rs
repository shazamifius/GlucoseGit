//! **Le titre d'une membrane s'annule** (sa note du 27/11, `text-n3rk-2584` : *« il est enregistré
//! dans la Time Machine mais ne possède pas de Ctrl+Z »*).

use crate::app::GlucoseApp;
use crate::interactions::text_edit::keys::Command;
use glucose_core::types::Annotation;

fn une_membrane(titre: &str) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    let m = Annotation::membrane("m", 0.0, 0.0, 600.0, 400.0);
    app.store.add_annotation(&board, m);
    app.store.ecrire_le_texte(&board, "m", titre);
    app
}

fn titre(app: &GlucoseApp) -> String {
    app.editable_text_of("m").expect("une membrane")
}

/// Écrire le titre, valider, `Ctrl+Z` : le titre d'avant revient, et `Ctrl+Y` le rétablit.
#[test]
fn test_le_titre_d_une_membrane_s_annule() {
    let mut app = une_membrane("avant");
    let entrees = app.store.undo_depth();
    app.start_text_edit("m".into(), titre(&app));
    app.apply_text_command(Command::Insert(" et après".into()), false);
    app.commit_editing();
    assert_eq!(titre(&app), "avant et après");
    assert_eq!(app.store.undo_depth(), entrees + 1, "une saisie = un geste");
    assert!(app.store.undo(), "il y a un geste à défaire");
    assert_eq!(titre(&app), "avant");
    assert!(app.store.redo());
    assert_eq!(titre(&app), "avant et après");
}

/// Un titre vide, écrit pour la première fois : défait, la membrane redevient sans titre.
#[test]
fn test_un_premier_titre_s_annule() {
    let mut app = une_membrane("");
    app.start_text_edit("m".into(), String::new());
    app.apply_text_command(Command::Insert("neuf".into()), false);
    app.commit_editing();
    assert_eq!(titre(&app), "neuf");
    assert!(app.store.undo());
    assert_eq!(titre(&app), "");
}

/// **Au début d'une saisie, `Ctrl+Z` remonte au geste d'avant** (sa note `text-n3rk-2584` : « un
/// Ctrl+Z interne en mode édition, mais c'est tout ») : rouvrir le titre puis `Ctrl+Z` défait le
/// titre d'avant et ferme la saisie ; ce qu'on a tapé, lui, se défait d'abord.
#[test]
fn test_au_debut_de_la_saisie_ctrl_z_remonte_au_geste_d_avant() {
    let mut app = une_membrane("avant");
    app.start_text_edit("m".into(), titre(&app));
    app.apply_text_command(Command::Insert(" et après".into()), false);
    app.commit_editing();
    app.start_text_edit("m".into(), titre(&app));
    app.apply_text_command(Command::Insert(" encore".into()), false);
    app.annuler();
    assert!(
        app.editing_session.is_some(),
        "ce qu'on a tapé se défait d'abord"
    );
    assert_eq!(
        app.editing_session.as_ref().map(|s| s.buffer.as_str()),
        Some("avant et après")
    );
    app.apply_text_command(Command::Undo, false);
    assert!(app.editing_session.is_none(), "la saisie se ferme");
    assert_eq!(titre(&app), "avant", "le titre d'avant revient");
    app.retablir();
    assert_eq!(titre(&app), "avant et après", "Ctrl+Y le rétablit");
}

/// `Ctrl+Y` sans rien à rétablir reste à la saisie : seul `Ctrl+Z` remonte au geste d'avant.
#[test]
fn test_ctrl_y_sans_avenir_reste_a_la_saisie() {
    let mut app = une_membrane("avant");
    app.start_text_edit("m".into(), titre(&app));
    app.apply_text_command(Command::Redo, false);
    assert!(app.editing_session.is_some(), "on écrit toujours");
}

/// **`Entrée` valide le titre** (vu au pilote le 30/11 : il y laissait « Avant apres\n ») ; dans
/// un texte, elle va toujours à la ligne.
#[test]
fn test_entree_valide_le_titre_et_va_a_la_ligne_dans_un_texte() {
    let mut app = une_membrane("avant");
    app.start_text_edit("m".into(), titre(&app));
    app.apply_text_command(Command::Insert(" après".into()), false);
    app.apply_text_command(Command::Insert("\n".into()), false);
    assert!(app.editing_session.is_none(), "Entrée valide le titre");
    assert_eq!(titre(&app), "avant après");
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("t", 0.0, 600.0, "un"));
    app.start_text_edit("t".into(), "un".into());
    app.apply_text_command(Command::Insert("\n".into()), false);
    let ligne = app.editing_session.as_ref().map(|s| s.buffer.clone());
    assert!(
        ligne.is_some_and(|l| l.contains('\n')),
        "un texte va à la ligne"
    );
}
