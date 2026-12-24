//! La question des noms en double, de bout en bout, sur de vrais fichiers.

use super::*;
use crate::persist::disque::tests::{application, dossier};
use std::path::Path;

/// Un domaine né à cet instant, porté par un texte qui le dit.
fn poser(app: &mut GlucoseApp, nom: &str, instant: i64, texte: &str) -> String {
    let allure = ("#0af".to_string(), "X".to_string());
    let id = (app.store).creer_un_domaine(nom, allure, instant);
    let id = id.expect("un nom libre");
    let tableau = app.store.project.active_board_id.clone();
    let mut t = Annotation::text(format!("t-{instant}-{nom}"), 0.0, 0.0, texte);
    t.domains_mut().push(glucose_core::types::DomainAssignment {
        domain_id: id.clone(),
        weight: 1.0,
    });
    app.store.add_annotation(&tableau, t);
    id
}

/// Un document enregistré puis fermé, dont chaque domaine est né à l'instant 6.
fn un_autre(d: &Path, nom: &str, domaines: &[(&str, &str)]) -> PathBuf {
    let chemin = d.join(format!("{nom}.glucose"));
    let mut app = application(d);
    for (domaine, texte) in domaines {
        poser(&mut app, domaine, 6, texte);
    }
    app.save_to(chemin.clone());
    assert!(app.fermer_le_document());
    chemin
}

/// La question posée, au tour suivant de la boucle.
fn question(app: &mut GlucoseApp) -> Option<Question> {
    app.suivre_les_imports();
    match &app.ui.question {
        Some((q, Suite::Sujets)) => Some(q.clone()),
        _ => None,
    }
}

/// Répond, avec ces mots dans le champ s'il y en a un.
fn repondre(app: &mut GlucoseApp, reponse: Reponse, tape: Option<&str>) {
    if let (Some(tape), Some((q, _))) = (tape, &mut app.ui.question) {
        q.champ.as_mut().expect("un champ").texte = tape.into();
    }
    app.repondre_a_la_question(Some(reponse));
}

fn noms(app: &GlucoseApp) -> Vec<&str> {
    let domaines = app.store.project.domains.iter();
    domaines.map(|d| d.name.as_str()).collect()
}

/// Les domaines que portent les textes de l'onglet actif.
fn portes(app: &GlucoseApp) -> Vec<String> {
    let tableau = app.store.active_board().expect("un tableau");
    let textes = tableau.annotations.iter();
    textes
        .flat_map(|a| a.domains().iter().map(|d| d.domain_id.clone()))
        .collect()
}

/// **« Oui »** : une question qui montre les deux côtés, rien avant la réponse, puis un seul domaine.
#[test]
fn sujets_504_oui_les_reunit_en_un_geste() {
    let d = dossier("sujets-oui");
    let autre = un_autre(&d, "Jeu", &[("eau", "L'eau du jeu ralentit. Suite.")]);
    let mut app = application(&d);
    let ici = poser(&mut app, "Eau", 5, "L'eau mouille.");
    let avant = app.store.project.clone();
    app.ajouter_un_document(&autre);
    let q = question(&mut app).expect("la question");
    assert_eq!(q.titre, "Importer « Jeu »");
    for dit in [
        "• eau",
        "ici : « L'eau mouille. »",
        "importé : « L'eau du jeu ralentit. »",
    ] {
        assert!(q.texte.contains(dit), "{dit} : {}", q.texte);
    }
    assert_eq!(app.store.project, avant, "rien avant la réponse");
    repondre(&mut app, Reponse::Oui, None);
    assert_eq!(noms(&app), ["Eau"]);
    assert_eq!(portes(&app), [ici]);
    assert_eq!(question(&mut app), None);
    assert!(app.store.undo());
    assert_eq!(app.store.project, avant, "un seul geste");
}

/// **« Non » fait préciser** : tel quel, vide ou déjà pris, le nom se redemande avec ce qu'on avait
/// tapé ; précisé, il entre. « Retour » rend la première question.
#[test]
fn sujets_504_non_fait_preciser_le_mot() {
    let d = dossier("sujets-non");
    let autre = un_autre(&d, "Zoo", &[("Python", "Un grand serpent.")]);
    let mut app = application(&d);
    poser(&mut app, "Python", 5, "Un langage.");
    poser(&mut app, "Feu", 5, "Le feu.");
    let avant = app.store.project.clone();
    app.ajouter_un_document(&autre);
    question(&mut app).expect("la question");
    repondre(&mut app, Reponse::Non, None);
    let q = question(&mut app).expect("le champ");
    assert_eq!(q.champ.expect("un champ").texte, "Python");
    repondre(&mut app, Reponse::Non, None);
    assert_eq!(question(&mut app).expect("la première").champ, None);
    repondre(&mut app, Reponse::Non, None);
    for (tape, dit) in [
        ("Python", "Aucun nom n'a changé"),
        ("  ", "a besoin d'un nom"),
        ("feu", "« Feu » existe déjà"),
    ] {
        question(&mut app).expect("le champ");
        repondre(&mut app, Reponse::Oui, Some(tape));
        let q = question(&mut app).expect("elle se repose");
        assert!(q.texte.contains(dit), "{tape} : {}", q.texte);
        assert_eq!(q.champ.expect("un champ").texte, tape, "gardé");
        assert_eq!(app.store.project, avant);
    }
    repondre(&mut app, Reponse::Oui, Some("Python serpent"));
    assert_eq!(noms(&app), ["Python", "Feu", "Python serpent"]);
    assert_eq!(portes(&app), ["python@6"]);
}

/// **Plusieurs noms, une question** ; et l'un peut être le même quand l'autre ne l'est pas.
#[test]
fn sujets_504_une_question_pour_tout_l_import() {
    let d = dossier("sujets-plusieurs");
    let deux = [
        ("Eau", "L'eau."),
        ("Python", "Un serpent."),
        ("Mer", "La mer."),
    ];
    let autre = un_autre(&d, "Zoo", &deux);
    let mut app = application(&d);
    poser(&mut app, "Python", 5, "Un langage.");
    let eau = poser(&mut app, "Eau", 5, "Elle mouille.");
    app.ajouter_un_document(&autre);
    let q = question(&mut app).expect("la question");
    assert!(q.texte.contains("• Eau") && q.texte.contains("• Python"));
    assert!(!q.texte.contains("Mer"), "elle n'est pas en double");
    repondre(&mut app, Reponse::Non, None);
    let q = question(&mut app).expect("le champ");
    assert_eq!(q.champ.expect("un champ").texte, "Eau ; Python");
    repondre(&mut app, Reponse::Oui, Some("Python serpent"));
    let q = question(&mut app).expect("il manque un nom");
    assert!(q.texte.contains("Il faut 2 noms"), "{}", q.texte);
    repondre(&mut app, Reponse::Oui, Some("Eau;Python serpent"));
    assert_eq!(noms(&app), ["Python", "Eau", "Python serpent", "Mer"]);
    assert_eq!(portes(&app), [eau, "python@6".into(), "mer@6".into()]);
}

/// **Renoncer ne laisse rien**, et le document suivant pose la sienne ; un nom né ici pendant la
/// question la repose, au lieu de se réunir.
#[test]
fn sujets_504_renoncer_ne_laisse_rien() {
    let d = dossier("sujets-renoncer");
    let un = un_autre(&d, "Un", &[("Eau", "L'une.")]);
    let deux = un_autre(&d, "Deux", &[("Eau", "L'autre."), ("Feu", "Le feu.")]);
    let mut app = application(&d);
    poser(&mut app, "Eau", 5, "Celle d'ici.");
    app.ajouter_un_document(&un);
    app.ajouter_un_document(&deux);
    let onglets = app.store.project.boards.len();
    assert_eq!(
        question(&mut app).expect("la première").titre,
        "Importer « Un »"
    );
    repondre(&mut app, Reponse::Annuler, None);
    assert_eq!(app.store.project.boards.len(), onglets);
    assert_eq!(
        question(&mut app).expect("la suivante").titre,
        "Importer « Deux »"
    );
    poser(&mut app, "Feu", 7, "Né pendant la question.");
    repondre(&mut app, Reponse::Oui, None);
    assert_eq!(app.store.project.boards.len(), onglets, "pas encore");
    assert!(question(&mut app).expect("reposée").texte.contains("• Feu"));
    repondre(&mut app, Reponse::Oui, None);
    assert_eq!(app.store.project.boards.len(), onglets + 1);
    assert_eq!(noms(&app), ["Eau", "Feu"]);
}

/// Le séparateur n'est jamais un signe d'un des noms.
#[test]
fn sujets_504_un_nom_qui_porte_le_separateur() {
    let h = |nom: &str| Homonyme {
        id: nom.into(),
        nom: nom.into(),
        refus: None,
    };
    let deux = [h("a;b"), h("c")];
    assert_eq!(separateur(&deux), '|');
    let lus = lire_les_noms(&deux, "a;b | d");
    assert_eq!(lus, Ok(vec![Sujet::LeMeme, Sujet::Autre("d".into())]));
}

/// Tout ce que porte l'onglet d'une autre fenêtre, copié ; puis collé dans celle-ci.
fn coller_depuis(d: &Path, app: &mut GlucoseApp, domaines: &[(&str, &str)]) {
    let mut autre = application(d);
    autre.save_to(d.join("Jeu.glucose"));
    for (domaine, texte) in domaines {
        poser(&mut autre, domaine, 6, texte);
    }
    let textes = domaines.iter().map(|(nom, _)| format!("t-6-{nom}"));
    autre.store.set_selected_annotation_ids(textes.collect());
    autre.copy_selection(false);
    autre.suivre_les_echanges(true);
    app.paste_from_clipboard();
    app.suivre_les_echanges(true);
}

/// **Coller des nœuds d'un autre document pose la même question que l'import** : rien n'est collé
/// avant la réponse, et renoncer ne laisse rien.
#[test]
fn collage_506_un_nom_ne_ailleurs_se_demande_avant_de_coller() {
    let d = dossier("collage-demande");
    let mut app = application(&d);
    let ici = poser(&mut app, "Eau", 5, "L'eau mouille.");
    let avant = app.store.project.clone();
    for (reponse, colle) in [(Reponse::Annuler, false), (Reponse::Oui, true)] {
        coller_depuis(&d, &mut app, &[("eau", "L'eau du jeu ralentit. Suite.")]);
        let q = question(&mut app).expect("la question");
        assert_eq!(q.titre, "Coller des nœuds d'un autre document");
        assert!(
            q.texte.contains("collé : « L'eau du jeu ralentit. »"),
            "{}",
            q.texte
        );
        assert_eq!(q.choix.last().expect("un choix").0, "Ne pas coller");
        assert_eq!(app.store.project, avant, "rien avant la réponse");
        repondre(&mut app, reponse, None);
        assert_eq!(question(&mut app), None);
        assert_eq!(app.store.project != avant, colle);
    }
    assert_eq!(noms(&app), ["Eau"]);
    assert_eq!(portes(&app), [ici.clone(), ici]);
    assert!(app.store.undo());
    assert_eq!(app.store.project, avant, "un seul geste");
}

/// **Rien à régler : le collage ne demande rien.**
#[test]
fn collage_506_un_nom_libre_se_colle_sans_question() {
    let d = dossier("collage-libre");
    let mut app = application(&d);
    poser(&mut app, "Eau", 5, "L'eau mouille.");
    coller_depuis(&d, &mut app, &[("Feu", "Le feu.")]);
    assert_eq!(question(&mut app), None);
    assert_eq!(noms(&app), ["Eau", "Feu"]);
    assert_eq!(portes(&app), ["eau@5", "feu@6"]);
}

/// **La question d'un import s'en va avec son document** (🐞 274) : sa réponse ne pose rien dans le suivant.
#[test]
fn quitter_274_la_question_d_un_import_part_avec_son_document() {
    let d = dossier("sujets-quitter");
    let autre = un_autre(&d, "Jeu", &[("eau", "L'eau du jeu ralentit.")]);
    let mut app = application(&d);
    poser(&mut app, "Eau", 5, "L'eau mouille.");
    app.ajouter_un_document(&autre);
    question(&mut app).expect("la question");
    app.adopter_un_document_vierge();
    assert!(app.ui.question.is_none(), "elle se ferme");
    assert_eq!(question(&mut app), None, "et ne revient pas");
}
