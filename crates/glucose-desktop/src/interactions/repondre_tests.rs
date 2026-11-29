//! « Répondre » par la vraie commande — celle du menu d'un nœud et de la palette (fiche 201).

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use glucose_core::types::Annotation;

/// Un texte choisi, et sa voisine de droite, collée : la réponse ne peut pas s'y poser.
fn application() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    let accueil: Vec<String> = (app.store.active_board().into_iter())
        .flat_map(|b| b.annotations.iter().map(|a| a.id().to_string()))
        .collect();
    let accueil: Vec<&str> = accueil.iter().map(String::as_str).collect();
    app.store.remove_annotations(&board, &accueil);
    app.store
        .add_annotation(&board, Annotation::text("note", 0.0, 0.0, "une question ?"));
    app.store
        .add_annotation(&board, Annotation::text("voisine", 250.0, 0.0, "à côté"));
    app.store.set_selected_annotation_ids(vec!["note".into()]);
    app.store.journal.clear();
    app
}

fn la_reponse(app: &GlucoseApp) -> Option<(String, String)> {
    let b = app.store.active_board()?;
    b.annotations.iter().find_map(|a| match a {
        Annotation::Arrow {
            id,
            source_id: Some(s),
            target_id: Some(t),
            text,
            ..
        } if t == "note" && text.as_deref() == Some("réponse") => Some((s.clone(), id.clone())),
        _ => None,
    })
}

/// Il ne reste que la note et sa voisine : aucune flèche qui pende.
fn restent_seules(app: &GlucoseApp) {
    let ids: Vec<_> = (app.store.active_board().into_iter())
        .flat_map(|b| b.annotations.iter().map(|a| format!("{a:?}")))
        .collect();
    assert_eq!(ids.len(), 2, "{ids:#?}");
}

#[test]
fn repondre_201_un_geste_pose_le_texte_a_cote_et_la_fleche() {
    let mut app = application();
    assert!(app.s_applique(Commande::Repondre));
    app.executer(Commande::Repondre);
    let (texte, _) = la_reponse(&app).expect("la flèche « réponse » va au nœud");
    let session = app
        .editing_session
        .as_ref()
        .expect("la réponse s'ouvre en écriture");
    assert_eq!(session.ann_id, texte);
    let b = app.store.active_board().expect("un tableau");
    let boite = |id: &str| {
        b.annotations
            .iter()
            .find(|a| a.id() == id)
            .and_then(Annotation::rect)
            .expect("une boîte")
    };
    let (neuve, note, voisine) = (boite(&texte), boite("note"), boite("voisine"));
    assert!(
        !neuve.overlaps(note) && !neuve.overlaps(voisine),
        "{neuve:?}"
    );

    // Écrite puis défaite : le texte et la flèche partent du même Ctrl+Z.
    app.editing_session.as_mut().expect("ouverte").buffer = "oui".into();
    app.commit_editing();
    let ecrit = app
        .store
        .project
        .annotation(&app.store.project.active_board_id, &texte);
    assert_eq!(
        ecrit.and_then(Annotation::own_text),
        Some("oui".to_string())
    );
    app.store.undo();
    app.store.undo();
    assert!(la_reponse(&app).is_none());
    restent_seules(&app);
}

/// Vidée avant d'être écrite, la réponse disparaît — et sa flèche avec elle, rien ne pend.
#[test]
fn repondre_201_une_reponse_vide_part_avec_sa_fleche() {
    let mut app = application();
    app.executer(Commande::Repondre);
    app.editing_session.as_mut().expect("ouverte").buffer = String::new();
    app.commit_editing();
    assert!(la_reponse(&app).is_none());
    restent_seules(&app);
}

/// Une flèche n'a pas de place à côté d'elle ; deux nœuds, pas une seule réponse.
#[test]
fn repondre_201_seulement_a_un_noeud_seul() {
    let mut app = application();
    app.store
        .set_selected_annotation_ids(vec!["note".into(), "voisine".into()]);
    assert!(!app.s_applique(Commande::Repondre));
    app.executer(Commande::Repondre);
    let (texte, fleche) = {
        app.store.set_selected_annotation_ids(vec!["note".into()]);
        app.executer(Commande::Repondre);
        app.commit_editing();
        la_reponse(&app).expect("posée")
    };
    assert_ne!(texte, fleche);
    app.store.set_selected_annotation_ids(vec![fleche]);
    assert!(!app.s_applique(Commande::Repondre));
}
