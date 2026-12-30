//! `Entrée` fait ce que fait un double-clic (fiche 654).

use super::*;
use winit::event::ElementState;
use winit::keyboard::{Key, NamedKey};

fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
    }
    app.store
        .add_annotation(&board, Annotation::text("t", 0.0, 0.0, "bonjour"));
    app.store
        .add_annotation(&board, Annotation::arrow("f", 0.0, 300.0, 400.0, 300.0));
    app.store
        .add_annotation(&board, Annotation::membrane("m", 600.0, 0.0, 400.0, 300.0));
    app.store.clear_selection();
    app
}

fn entree(app: &mut GlucoseApp) {
    app.handle_shortcut_input(&Key::Named(NamedKey::Enter), ElementState::Pressed);
}

/// **Un texte ou une flèche s'ouvre à l'écriture, une membrane se laisse entrer** ; rien ou deux
/// nœuds choisis, la touche ne fait rien.
#[test]
fn test_654_entree_ouvre_le_noeud_choisi() {
    for id in ["t", "f"] {
        let mut app = app();
        app.store.select_annotation(id.to_string(), false);
        entree(&mut app);
        let ecrit = app.editing_session.as_ref().map(|s| s.ann_id.clone());
        assert_eq!(ecrit.as_deref(), Some(id), "on écrit dans « {id} »");
    }
    let mut dans = app();
    dans.store.select_annotation("m".to_string(), false);
    entree(&mut dans);
    assert!(dans.focus.membrane().is_some(), "on est dans la membrane");

    let mut rien = app();
    entree(&mut rien);
    assert!(rien.editing_session.is_none(), "rien de choisi");
    rien.store.select_annotation("t".to_string(), true);
    rien.store.select_annotation("f".to_string(), true);
    entree(&mut rien);
    assert!(rien.editing_session.is_none(), "deux nœuds : lequel ?");
}

/// **Un dossier s'offre, une tuile de fichier et une photo non** : « Écrire » y mentirait.
#[test]
fn test_654_ce_qui_ne_s_ecrit_pas_ne_s_offre_pas() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let dossier = glucose_core::types::CanvasFolder::new("d", "Dossier", "");
    app.store.create_folder(&board, dossier);
    app.store.clear_selection();
    app.store.select_folder("d".to_string(), false);
    assert_eq!(a_ouvrir(&app.store), Some(AOuvrir::Dossier("d".into())));

    let mut tuile = Annotation::sticky("p", 0.0, 600.0, "notes.pdf");
    if let Annotation::Sticky { source_file, .. } = &mut tuile {
        *source_file = Some("/tmp/notes.pdf".into());
    }
    app.store.add_annotation(&board, tuile);
    app.store.clear_selection();
    app.store.select_annotation("p".to_string(), false);
    assert_eq!(a_ouvrir(&app.store), None);
}

/// **`Entrée` gardée enfoncée n'écrit pas dans le texte qu'elle vient d'ouvrir** ; relâchée puis frappée,
/// elle va à la ligne.
#[test]
fn test_654_entree_tenue_n_ajoute_aucune_ligne() {
    use crate::interactions::shortcuts::Frappe;
    let mut app = app();
    app.store.select_annotation("t".to_string(), false);
    let touche = Key::Named(NamedKey::Enter);
    let frapper = |app: &mut GlucoseApp, appuyee: bool, repetee: bool| {
        app.frapper(&Frappe {
            logique: &touche,
            raccourci: touche.clone(),
            appuyee,
            texte: appuyee.then_some("\r"),
            repetee,
        });
    };
    let ecrit = |app: &GlucoseApp| app.editing_session.as_ref().map(|s| s.buffer.clone());
    frapper(&mut app, true, false);
    for _ in 0..5 {
        frapper(&mut app, true, true);
    }
    assert_eq!(ecrit(&app).as_deref(), Some("bonjour"), "tenue");
    frapper(&mut app, false, false);
    frapper(&mut app, true, false);
    assert_eq!(
        ecrit(&app).as_deref(),
        Some("bonjour\n"),
        "frappée de nouveau"
    );
}
