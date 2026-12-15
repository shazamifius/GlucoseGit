//! **🐞 122 — l'accord « Toujours » oublié** (le chef, 15/12 18 h 08 ; fiche 346) : il a dû cliquer
//! « Autoriser » à chaque relance, alors que son document était retenu. La Time Machine rechargeait
//! le passé, puis le présent, comme un autre document : l'identité du document devenait celle d'un
//! instant, et l'accord, attaché à son chemin, ne valait plus — jusqu'à la fermeture. Un agent qui
//! appelle pendant qu'on regarde le passé fait lui-même l'aller-retour (`au_present`).

use super::tests::{app_et_boite, appeler, en_erreur, existe};
use crate::agents::toujours::Toujours;
use crate::agents::Boite;
use crate::app::GlucoseApp;
use crate::dock::temps::TempsIntent;
use crate::persist::disque::tests::{rouvrir, trois_gestes};

/// Son document, ouvert par son fichier comme au lancement, son chemin retenu « Toujours ».
fn ouvert_et_retenu(nom: &str) -> (GlucoseApp, Boite) {
    let (ecrit, chemin, _) = trois_gestes(nom);
    drop(ecrit);
    let d = chemin.parent().expect("dossier").to_path_buf();
    let (porte, boite) = app_et_boite();
    let mut app = rouvrir(&d, &chemin);
    app.lancement.agents = porte.lancement.agents;
    app.lancement.agents.toujours = Toujours::depuis(d.join("agents-toujours.txt"));
    app.lancement
        .agents
        .toujours
        .retenir(&chemin.display().to_string());
    app.basculer_la_machine();
    (app, boite)
}

/// Un agent écrit ; aucune question ne se pose, et son nœud existe.
fn passe_sans_question(app: &mut GlucoseApp, boite: &Boite, id: &str, quand: &str) {
    let arguments = format!(r#"{{"id":"{id}","texte":"x","x":900,"y":900}}"#);
    let reponse = appeler(boite, "le terminal", "glucose_poser_texte", &arguments);
    app.suivre_les_agents();
    assert!(app.ui.question.is_none(), "{quand} : aucune question");
    assert!(!en_erreur(&reponse.try_recv().expect("répondu")), "{quand}");
    let vu = app.au_present(|a| existe(a, id));
    assert!(vu, "{quand} : son nœud est au présent");
}

#[test]
fn bug_122_un_voyage_dans_le_temps_garde_l_accord_toujours() {
    let (mut app, boite) = ouvert_et_retenu("bug-122");
    passe_sans_question(&mut app, &boite, "avant", "ouvert");
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    passe_sans_question(&mut app, &boite, "passe", "le passé regardé");
    app.agir_dans_le_temps(TempsIntent::Maintenant);
    passe_sans_question(&mut app, &boite, "apres", "revenu au présent");
}
