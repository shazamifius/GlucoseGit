//! **LECTEUR-1** (fiche 193) : un lecteur ouvre la saisie d'un texte pour y choisir et copier,
//! jamais pour écrire ; celle d'un nœud refusé ne s'ouvre pas.

use crate::app::GlucoseApp;
use crate::boite_noire::enregistrement::travail::tests::travail_note;
use crate::interactions::text_edit::keys::Command;
use glucose_core::types::Annotation;

fn tampon(app: &GlucoseApp) -> Option<String> {
    app.editing_session.as_ref().map(|s| s.buffer.clone())
}

#[test]
fn lecteur_1_il_choisit_sans_ecrire() {
    let mut app = GlucoseApp::new();
    let tableau = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&tableau, Annotation::text("t", 0.0, 0.0, "abc"));
    assert!(app.store.rejoindre("c9", false, 0));

    app.start_text_edit("t".into(), "abc".into());
    assert_eq!(tampon(&app).as_deref(), Some("abc"), "la saisie s'ouvre");
    let refus = |app: &GlucoseApp| {
        app.store
            .partage
            .as_ref()
            .map_or(0, |p| p.defaits_au_lecteur)
    };
    assert_eq!(refus(&app), 0, "ouvrir n'est pas écrire");
    app.apply_text_command(Command::SelectAll, false);
    let choisi = app.editing_session.as_ref().map(|s| s.selection);
    assert!(choisi.is_some_and(|c| !c.is_empty()), "il choisit");
    assert_eq!(refus(&app), 0, "choisir n'est pas écrire");
    for c in [
        Command::Insert("x".into()),
        Command::Delete(
            glucose_core::text::selection::Motion::Char,
            glucose_core::text::selection::Direction::Backward,
        ),
        Command::Cut,
        Command::Paste,
    ] {
        app.apply_text_command(c, false);
    }
    assert_eq!(tampon(&app).as_deref(), Some("abc"), "rien ne s'écrit");
    assert_eq!(refus(&app), 4, "il le saura");
    app.apply_text_command(Command::Commit, false);
    assert!(app.editing_session.is_none());
    assert_eq!(refus(&app), 4, "sortir n'est pas écrire");

    app.start_text_edit("absent".into(), String::new());
    assert!(app.editing_session.is_none(), "un nœud refusé n'ouvre rien");
}

/// **Une saisie fermée sans être écrite se compte** (fiche 593) : le canevas ne se modifie plus, ou un autre document prend la
/// place. Une saisie écrite, ou qui n'a rien changé, ne dit rien ; aucun mot de l'utilisateur n'est dans le journal.
#[test]
fn travail_593_une_saisie_non_ecrite_se_compte() {
    let d = crate::epreuve::Dossier::nouveau("saisie-non-ecrite");
    let mut app = GlucoseApp::new();
    let _ = app.chronique.ouvrir_la_boite_noire(&d);
    let tableau = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&tableau, Annotation::text("t", 0.0, 0.0, "abc"));
    let ouvrir = |app: &mut GlucoseApp| app.start_text_edit("t".into(), "abc".into());
    let taper = |app: &mut GlucoseApp| {
        app.editing_session.as_mut().expect("ouverte").buffer = "un secret".into();
    };
    let neuf = |app: &mut GlucoseApp| {
        let projet = app.store.project.clone();
        app.adopter_le_projet(projet, Default::default());
    };
    ouvrir(&mut app);
    neuf(&mut app);
    assert!(travail_note(&app).is_empty(), "rien n'y a changé");
    ouvrir(&mut app);
    taper(&mut app);
    neuf(&mut app);
    assert_eq!(
        travail_note(&app),
        ["saisie_non_ecrite"],
        "un autre document"
    );
    ouvrir(&mut app);
    taper(&mut app);
    app.commit_editing();
    assert_eq!(travail_note(&app).len(), 1, "écrite");
    app.start_text_edit("t".into(), "un secret".into());
    app.editing_session.as_mut().expect("ouverte").buffer = "encore".into();
    assert!(app.store.rejoindre("c9", false, 0));
    app.commit_editing();
    assert_eq!(travail_note(&app).len(), 2, "un lecteur n'écrit pas");
    let boite = app.chronique.boite_noire().expect("ouverte");
    let texte = std::fs::read_to_string(boite.chemin()).expect("lisible");
    assert!(!texte.contains("secret") && !texte.contains("encore"));
}
