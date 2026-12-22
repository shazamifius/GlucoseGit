//! **La question d'une copie de secours reste ouverte des jours** (fiche 455) : un Glucose laissé ouvert sert de relais entre
//! des appareils, et personne n'est devant l'écran. Les agents travaillent derrière elle, et elle n'est jamais chassée.

use super::*;

/// La question de la copie, à l'écran, sans réponse.
fn copie_demandee(app: &mut GlucoseApp) {
    let suite = Suite::CopieDeSecours(PathBuf::from("/nulle-part/essai.glucose-copie"));
    app.ui.question = Some((Default::default(), suite));
}

fn toujours_la(app: &GlucoseApp) -> bool {
    matches!(app.ui.question, Some((_, Suite::CopieDeSecours(_))))
}

fn poser(boite: &Boite, client: &str, id: &str) -> Receiver<String> {
    let arguments = format!(r#"{{"id":"{id}","texte":"x"}}"#);
    appeler(boite, client, "glucose_poser_texte", &arguments)
}

#[test]
fn copies_455_un_agent_autorise_lit_et_ecrit_derriere_la_question() {
    let (mut app, boite) = app_et_boite();
    autoriser(&mut app, &boite, "claude-code");
    copie_demandee(&mut app);
    let ecrit = poser(&boite, "claude-code", "a");
    let lit = appeler(&boite, "claude-code", "glucose_lire", "{}");
    app.suivre_les_agents();
    assert!(!en_erreur(&ecrit.try_recv().expect("écrit")));
    assert!(!en_erreur(&lit.try_recv().expect("lu")));
    assert!(existe(&app, "a") && toujours_la(&app));
}

/// Le document de l'utilisateur a « Toujours » : un nom jamais vu, après une relance, passe aussi.
#[test]
fn copies_455_un_nom_neuf_passe_dans_un_document_toujours() {
    let (document, retenus) = document_et_toujours("copie-455");
    let (mut avant, boite) = lancer(&document, &retenus);
    toujours(&mut avant, &boite, "claude-code");
    let (mut app, boite) = lancer(&document, &retenus);
    copie_demandee(&mut app);
    let ecrit = poser(&boite, "jamais vu", "b");
    app.suivre_les_agents();
    assert!(!en_erreur(&ecrit.try_recv().expect("écrit")));
    assert!(existe(&app, "b") && toujours_la(&app));
}

/// Sans accord : il le lit tout de suite, rien ne s'écrit, et la question de la copie n'est pas chassée.
#[test]
fn copies_455_sans_accord_il_lit_qu_une_autre_question_attend() {
    let (mut app, boite) = app_et_boite();
    copie_demandee(&mut app);
    let ecrit = poser(&boite, "inconnu", "c");
    app.suivre_les_agents();
    let ligne = ecrit.try_recv().expect("répondu tout de suite");
    assert!(
        en_erreur(&ligne) && ligne.contains("une autre question est ouverte"),
        "{ligne}"
    );
    assert!(!existe(&app, "c") && toujours_la(&app));
}
