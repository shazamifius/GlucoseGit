//! Jeter, reprendre : le document est toujours quelque part, entier, et l'écran dit où.

use super::*;
use crate::persist::disque::tests::dossier;
use crate::plateforme::corbeille::tests::la_corbeille_a_refuse;
use glucose_core::types::Annotation;

/// Glucose chez lui dans ce dossier, au bureau ou au téléphone, « Vacances » ouvert avec un texte.
fn ouvert(nom: &str, telephone: bool) -> (GlucoseApp, PathBuf) {
    let d = dossier(nom);
    let mut app = GlucoseApp::new();
    app.habiter(&d);
    app.ui.documents_ranges = telephone;
    noter(&mut app, "t1");
    let _ = std::fs::create_dir_all(&app.disque.documents);
    let chemin = app.disque.documents.join("Vacances.glucose");
    app.save_to(chemin.clone());
    assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
    (app, chemin)
}

fn noter(app: &mut GlucoseApp, id: &str) {
    let t = app.store.project.active_board_id.clone();
    let texte = Annotation::text(id, 0.0, 0.0, "à garder");
    app.store.add_annotation(&t, texte);
    app.consigner();
}

fn a(app: &GlucoseApp, id: &str) -> bool {
    let t = &app.store.project.active_board_id;
    app.store.project.annotation(t, id).is_some()
}

/// Ce que dit la liste, et ses rangées.
fn liste(app: &GlucoseApp) -> (String, Vec<String>) {
    let Some((q, Suite::Palette(_))) = &app.ui.question else {
        panic!(
            "la liste des documents : {:?}",
            app.ui.question.as_ref().map(|(q, _)| &q.titre)
        );
    };
    let rangees = q.choix.iter().map(|(l, _)| l.clone()).collect();
    (q.texte.clone(), rangees)
}

/// **Jeté sous les yeux, il se reprend tel qu'il était**, son dernier geste compris.
#[test]
fn jeter_732_le_document_ouvert_part_et_revient() {
    let (mut app, chemin) = ouvert("jeter-ouvert", false);
    noter(&mut app, "dernier");
    assert!(app.executer(crate::commandes::Commande::JeterLeDocument));
    if la_corbeille_a_refuse(&chemin) {
        // Refusé, il se rouvre sous les yeux, entier, et la liste le dit.
        assert!(liste(&app).0.contains("n'est pas jeté"));
        assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
        return assert!(a(&app, "t1") && a(&app, "dernier"));
    }
    assert!(!chemin.exists() && app.project_path.is_none());
    let (dit, rangees) = liste(&app);
    assert!(
        dit.starts_with("« Vacances » est à la corbeille de l'ordinateur."),
        "{dit}"
    );
    assert!(!rangees.contains(&"Vacances".to_string()), "{rangees:?}");
    assert!(rangees.contains(&"Reprendre « Vacances »".to_string()));
    app.repondre_a_la_question(Some(REPRENDRE));
    assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
    assert!(a(&app, "t1") && a(&app, "dernier"));
    assert!(app.disque.jete.is_none());
}

/// Son nom pris entre-temps : il revient à côté, et le dit. Rien n'est écrasé.
#[test]
fn jeter_732_reprendre_ne_prend_la_place_de_personne() {
    let (mut app, chemin) = ouvert("jeter-pris", false);
    app.adopter_un_document_vierge();
    app.jeter_le_document(&chemin);
    if la_corbeille_a_refuse(&chemin) {
        app.open_from(chemin);
        return assert!(a(&app, "t1"));
    }
    std::fs::write(&chemin, "un autre").expect("écrit");
    app.repondre_a_la_question(Some(REPRENDRE));
    let (dit, _) = liste(&app);
    assert!(dit.contains("s'appelle « Vacances 2 »"), "{dit}");
    assert_eq!(std::fs::read(&chemin).expect("lu"), b"un autre");
    app.open_from(chemin.with_file_name("Vacances 2.glucose"));
    assert!(a(&app, "t1"));
}

/// **Un travail sans nom se jette aussi**, et se retrouve : il a pris un nom en partant. Une feuille vide n'a rien à jeter.
#[test]
fn jeter_732_un_travail_sans_nom_se_reprend() {
    let mut app = GlucoseApp::new();
    app.habiter(&dossier("jeter-sans-nom"));
    assert!(
        !app.executer(crate::commandes::Commande::JeterLeDocument),
        "vide"
    );
    noter(&mut app, "t1");
    assert!(app.executer(crate::commandes::Commande::JeterLeDocument));
    if (app.project_path.as_deref()).is_some_and(la_corbeille_a_refuse) {
        return assert!(a(&app, "t1"));
    }
    assert!(app.project_path.is_none() && !a(&app, "t1"));
    app.repondre_a_la_question(Some(REPRENDRE));
    assert!(a(&app, "t1"));
}

/// **Refusé, rien ne bouge** : tenu par une autre fenêtre, ou des changements que son disque n'a pas pris.
#[test]
fn jeter_732_refuse_il_reste_et_le_dit() {
    let (tenant, chemin) = ouvert("jeter-tenu", false);
    let mut app = GlucoseApp::new();
    app.habiter(&dossier("jeter-tenu-autre"));
    app.jeter_le_document(&chemin);
    let (dit, rangees) = liste(&app);
    assert!(chemin.exists() && dit.contains(DEHORS), "{dit}");
    assert!(!rangees.iter().any(|r| r.starts_with("Reprendre")));
    drop(tenant);
    let attend = chemin_de_saisie(&app.disque.brouillons, &chemin);
    let textes = abri::chemin_des_textes(&attend);
    std::fs::create_dir_all(textes.parent().expect("un dossier")).expect("créé");
    std::fs::write(&textes, "x").expect("écrit");
    app.jeter_le_document(&chemin);
    assert!(chemin.exists() && liste(&app).0.contains(EN_ATTENTE));
}

/// **Au téléphone, « Jetés » dure** : relancé, on les y retrouve ; seul « Effacer » les efface, et il le demande.
#[test]
fn jeter_732_au_telephone_les_jetes_restent_jusqu_a_ce_qu_on_les_efface() {
    let (mut app, chemin) = ouvert("jeter-telephone", true);
    app.jeter_ce_document();
    let documents = app.disque.documents.clone();
    assert!(liste(&app).1.contains(&"Un document jeté…".to_string()));
    let mut relance = GlucoseApp::new();
    relance.habiter(documents.parent().expect("chez lui"));
    relance.ui.documents_ranges = true;
    relance.choisir_un_document();
    relance.repondre_a_la_question(Some(LES_JETES));
    let choix = relance
        .ui
        .question
        .as_ref()
        .map(|(q, _)| q.choix[0].0.clone());
    assert_eq!(choix.as_deref(), Some("Vacances"));
    relance.repondre_a_la_question(Some(Reponse::Choix(0)));
    assert!(chemin.exists());

    relance.jeter_le_document(&chemin);
    for (oui, reste) in [(Reponse::Annuler, 1), (Reponse::Oui, 0)] {
        relance.repondre_a_la_question(Some(LES_JETES));
        relance.repondre_a_la_question(Some(VIDER));
        relance.repondre_a_la_question(Some(oui));
        assert_eq!(corbeille::les_jetes(&relance.disque.documents).len(), reste);
    }
    assert!(!chemin.exists());
}

/// **Refusé pendant qu'on le regarde, il se rouvre** : on ne reste pas devant une feuille vide sans savoir où il est passé.
#[cfg(unix)]
#[test]
fn jeter_732_refuse_sous_les_yeux_il_se_rouvre() {
    let (mut app, chemin) = ouvert("jeter-refus-ouvert", true);
    std::fs::write(chemin.with_file_name("Jetés"), "un fichier").expect("à la place du dossier");
    app.jeter_ce_document();
    assert!(
        liste(&app).0.contains("n'est pas jeté"),
        "{}",
        liste(&app).0
    );
    assert_eq!(app.project_path.as_deref(), Some(chemin.as_path()));
    assert!(a(&app, "t1"));
}
