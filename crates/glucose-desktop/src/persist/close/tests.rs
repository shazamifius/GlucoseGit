//! SAVE-3 — fermer ne perd jamais de travail (R-48), et ne demande rien (fiche 743) ; la question qui reste, quand le disque
//! refuse, se dessine (POPUP-1).

use super::*;
use crate::persist::read_project_file;
use glucose_core::types::Annotation;
use std::path::PathBuf;

fn scratch(name: &str) -> PathBuf {
    let dir = crate::epreuve::le_sien();
    std::fs::create_dir_all(&dir).expect("le dossier temporaire du système doit être créable");
    dir.join(name)
}

/// **La croix, par le vrai chemin** : rend `true` si la fenêtre a le droit de partir. Un
/// document propre n'attend aucune réponse ; une question posée en attend une, et la fenêtre
/// reste.
pub(crate) fn fermer(app: &mut GlucoseApp) -> bool {
    app.fermer_puis(Apres::Quitter);
    app.ui.fermer_la_fenetre
}

/// **Un travail que rien ne prend** : ni son brouillon, ni un document. La croix a de quoi demander.
pub(crate) fn rien_ne_s_ecrit(app: &mut GlucoseApp) {
    let bloque = scratch("un-fichier-a-la-place");
    std::fs::write(&bloque, b"").expect("écrire");
    app.disque.brouillons = bloque.join("brouillons");
    app.disque.documents = bloque.join("documents");
    crate::persist::disque::tests::noter(app, "nulle-part", "nulle part");
    app.consigner();
    assert!(app.disque.ecriture.is_none() && app.is_dirty());
}

/// Salit le document d'une note, comme le ferait l'utilisateur.
pub(crate) fn dirty_app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board_id = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board_id,
        Annotation::Text {
            id: "travail-en-cours".into(),
            x: 0.0,
            y: 0.0,
            width: Some(200.0),
            height: Some(48.0),
            text: "ce texte ne doit pas disparaitre".into(),
            font_size: Some(14.0),
            color: None,
            cursor_pos: None,
            source_file: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Default::default(),
            libre: false,
        },
    );
    assert!(app.is_dirty());
    app
}

#[test]
fn test_save_3_a_clean_document_closes_without_asking() {
    let mut app = GlucoseApp::new();
    assert!(!app.is_dirty());
    assert!(fermer(&mut app), "un document propre se ferme sans un mot");
    assert!(app.ui.question.is_none(), "sans question");
}

/// **Jamais écrit, il l'est avant que la fenêtre ne parte**, et aucune question ne vient : elle était le seul chemin vers
/// « Ne pas enregistrer ».
#[test]
fn fermer_743_un_travail_sans_nom_se_range_et_la_fenetre_part() {
    let mut app = dirty_app();
    assert!(fermer(&mut app), "la croix ferme");
    assert!(app.ui.question.is_none(), "sans rien demander");
    let range = app.project_path.clone().expect("il a un nom");
    assert!(
        range.starts_with(&app.disque.documents),
        "parmi ses documents"
    );
    assert_eq!(
        crate::persist::documents::nom_de(&range),
        "ce texte ne doit pas disparaitre",
        "ses premiers mots"
    );
    let relu = read_project_file(&range).expect("relecture");
    assert_eq!(relu.project, app.store.project, "et tout y est");
}

#[test]
fn test_save_3_cancel_keeps_the_window_open_and_the_work_intact() {
    let mut app = dirty_app();
    assert!(
        !app.close_with(CloseChoice::Cancel),
        "Annuler ne doit pas fermer"
    );
    assert!(app.is_dirty(), "Annuler ne touche pas au document");
}

#[test]
fn test_save_3_discard_closes_and_writes_nothing() {
    let mut app = dirty_app();
    assert!(
        app.close_with(CloseChoice::Discard),
        "Ne pas enregistrer doit fermer"
    );
    assert!(
        app.project_path.is_none(),
        "partir sans attendre ne doit creer aucun document"
    );
}

#[test]
fn test_save_3_save_then_close_writes_the_file_first() {
    let path = scratch("fermeture-avec-enregistrement.glucose");
    let _ = std::fs::remove_file(&path);
    let mut app = dirty_app();
    app.project_path = Some(path.clone());

    assert!(
        app.close_with(CloseChoice::Save),
        "un enregistrement reussi autorise la fermeture"
    );
    assert!(
        !app.is_dirty(),
        "le document doit etre propre apres l'enregistrement"
    );
    assert!(
        path.exists(),
        "le fichier doit exister avant que la fenetre ne parte"
    );

    let reloaded = read_project_file(&path).expect("relecture");
    assert_eq!(
        reloaded.project, app.store.project,
        "le document ecrit differe"
    );
    std::fs::remove_file(&path).expect("nettoyage");
}

#[test]
fn test_save_3_a_failed_save_does_not_close_the_window() {
    // Le bug repare serait pire que l'original : fermer APRES avoir echoue a ecrire.
    let mut app = dirty_app();
    app.project_path = Some(PathBuf::from("C:/nulle-part/dossier-absent/projet.glucose"));

    assert!(
        !app.close_with(CloseChoice::Save),
        "un enregistrement rate doit garder la fenetre ouverte"
    );
    assert!(
        app.is_dirty(),
        "rien n'a ete ecrit : le document reste modifie"
    );
    let toast = app
        .ui
        .current_toast
        .as_ref()
        .expect("l'echec doit etre explique");
    assert!(
        toast.message.contains("Enregistrement impossible"),
        "toast : {}",
        toast.message
    );
}

/// **Un travail sans nom que le disque refuse** : ce qui garde d'abord, ce qui perd ensuite, et chaque réponse dit ce qu'elle fait.
#[test]
fn fermer_743_chaque_reponse_dit_ce_qu_elle_fait() {
    use crate::ui::question::{echappatoire, reponse_en_evidence};
    let libelles =
        |q: &Question| -> Vec<String> { q.choix.iter().map(|(l, _)| l.clone()).collect() };
    let q = laisser::question_du_brouillon("carnet", (3, false, true));
    assert!(q.texte.contains("carnet") && q.texte.contains("tes 3 derniers"));
    assert_eq!(
        libelles(&q),
        [
            "Enregistrer ailleurs…",
            "Réessayer",
            "Fermer et les perdre",
            "Annuler"
        ]
    );
    assert_eq!(reponse_en_evidence(&q), Some(laisser::AILLEURS));
    assert_eq!(echappatoire(&q), Some(Reponse::Annuler));
    // Au téléphone, aucun endroit à choisir.
    let q = laisser::question_du_brouillon("carnet", (1, false, false));
    assert_eq!(
        libelles(&q),
        ["Réessayer", "Fermer et le perdre", "Annuler"]
    );
    let q = laisser::question_du_brouillon("carnet", (1, true, false));
    assert!(q.texte.contains("à l'abri") && !q.texte.contains("perdu"));
}

/// Un nom qu'il n'a jamais écrit est peut-être celui d'un autre : il se range à côté, et le dit dans son nom.
#[test]
fn fermer_743_un_document_nomme_jamais_ecrit_ne_recouvre_rien() {
    let path = scratch("jamais-ecrit.glucose");
    std::fs::write(&path, b"un autre").expect("écrire");
    let mut app = dirty_app();
    app.project_path = Some(path.clone());
    assert!(fermer(&mut app));
    assert_eq!(std::fs::read(&path).expect("là"), b"un autre");
    let range = app.project_path.clone().expect("rangé");
    assert!(range
        .to_string_lossy()
        .contains("jamais-ecrit (ma version)"));
}
