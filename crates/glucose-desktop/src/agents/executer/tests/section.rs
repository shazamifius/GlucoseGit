//! **Un long texte se lit par parties** : ses titres et leur taille, puis la seule partie qu'on veut.

use super::appeler;
use crate::agents::json::Json;
use crate::app::GlucoseApp;

fn premier(j: &Json) -> Json {
    j.get("noeuds").and_then(Json::as_liste).expect("des nœuds")[0].clone()
}

#[test]
fn mcp_section_les_titres_puis_une_seule_partie() {
    let mut app = GlucoseApp::new();
    let long = "Un mot de plus. ".repeat(40);
    let note =
        format!(r#"{{"id":"n","texte":"**1. La 52.** {long}\n\n**2. Le serveur** : prêt."}}"#);
    appeler(&mut app, "glucose_poser_texte", &note);

    let titres = premier(&appeler(
        &mut app,
        "glucose_lire",
        r#"{"ids":["n"],"niveau":"titres"}"#,
    ));
    let dits = titres
        .get("titres")
        .and_then(Json::as_liste)
        .expect("des titres");
    let t: Vec<_> = (dits.iter())
        .filter_map(|t| t.get("titre").and_then(Json::as_str))
        .collect();
    assert_eq!(t, ["1. La 52.", "2. Le serveur"]);
    assert_eq!(dits[1].get("taille").and_then(Json::as_f64), Some(25.0));
    assert!(titres.get("texte").is_none());

    let lue = premier(&appeler(
        &mut app,
        "glucose_lire",
        r#"{"ids":["n"],"section":"SERVEUR"}"#,
    ));
    assert_eq!(
        lue.get("section").and_then(Json::as_str),
        Some("**2. Le serveur** : prêt.")
    );
    assert!(lue.get("texte").is_none() && lue.get("titres").is_none());

    // Aucun titre ne le dit : les titres viennent, pour choisir.
    let rate = premier(&appeler(
        &mut app,
        "glucose_lire",
        r#"{"ids":["n"],"section":"iPad"}"#,
    ));
    assert!(rate.get("section").is_none() && rate.get("titres").is_some());
    let seule = app.executer_pour_un_agent("glucose_lire", &super::args(r#"{"section":"iPad"}"#));
    assert!(seule.is_err_and(|e| e.contains("« ids »")));
}
