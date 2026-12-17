//! **Une IA travaille au présent** (fiche 230 § 4) : ce qu'elle pose pendant qu'on regarde le
//! passé dans la Time Machine reste — dans le présent, sur le disque — et le passé regardé ne
//! bouge pas sous les yeux.

use super::tests::{rouvrir, trois_gestes};
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use crate::dock::temps::TempsIntent;
use glucose_core::store::journal::Main;

/// Ce que l'écran montre : le passé regardé, sinon le présent (🐞 31).
fn ids(app: &GlucoseApp) -> Vec<String> {
    let notes = app.vu().project.boards[0].annotations.iter();
    notes.map(|a| a.id().to_string()).collect()
}

#[test]
fn ia_ce_qu_elle_pose_pendant_le_passe_reste_au_present() {
    let (mut app, chemin, etats) = trois_gestes("ia-au-present");
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    let pose = Json::lire(r#"{"id":"ia","texte":"Pendant le passé","x":900,"y":900}"#).unwrap();
    // Comme la porte des agents : leur main pendant l'appel (MAIN-1).
    let main = Main::Agent("l-ia-du-passe".into());
    let humain = std::mem::replace(&mut app.store.journal.main, main);
    let issue = app.executer_pour_un_agent("glucose_poser_texte", &pose);
    app.store.journal.main = humain;
    assert!(issue.is_ok(), "{issue:?}");
    assert_eq!(ids(&app), etats[1], "le passé regardé n'a pas bougé");
    assert_eq!(app.dock_manager.temps.regarde, Some(1));
    // Ce qu'elle lit pendant le passé, c'est aussi le présent.
    let lire = Json::lire(r#"{"ids":["ia"]}"#).unwrap();
    let lu = app.executer_pour_un_agent("glucose_lire", &lire).unwrap();
    assert!(!format!("{lu:?}").contains("introuvables"), "{lu:?}");

    app.agir_dans_le_temps(TempsIntent::Maintenant);
    assert!(
        ids(&app).contains(&"ia".to_string()),
        "son nœud est au présent"
    );
    // Une image passe : son geste s'écrit, et l'histoire dit sa main.
    super::tests::image_suivante(&mut app);
    let lu = app.executer_pour_un_agent("glucose_lire", &lire).unwrap();
    let lu = format!("{lu:?}");
    assert!(lu.contains("l-ia-du-passe"), "signé de sa main : {lu}");
    assert!(app.fermer_le_document());
    let relu = rouvrir(chemin.parent().unwrap(), &chemin);
    assert!(ids(&relu).contains(&"ia".to_string()), "et sur le disque");
}
