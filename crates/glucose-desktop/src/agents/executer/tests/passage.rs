//! **Une IA change un passage d'un long nœud** par sa porte : l'empreinte neuve en retour, jamais le texte, et un refus qui aide.

use super::{appeler, args, texte_de};
use crate::agents::json::Json;
use crate::app::GlucoseApp;

fn empreinte(v: &Json) -> String {
    let dit = v.get("empreinte").and_then(Json::as_str);
    dit.unwrap_or_else(|| panic!("pas d'empreinte : {}", v.ecrire()))
        .to_string()
}

fn un_long_noeud() -> (GlucoseApp, String) {
    let mut app = GlucoseApp::new();
    let long: String = (0..400)
        .map(|k| format!("- ligne {k} : ouvert\\n"))
        .collect();
    let pose = format!(r#"{{"id":"doc","texte":"{long}"}}"#);
    appeler(&mut app, "glucose_poser_texte", &pose);
    (app, long.replace("\\n", "\n"))
}

#[test]
fn passage_ia_la_reponse_rend_l_empreinte_que_la_lecture_dira() {
    let (mut app, long) = un_long_noeud();
    let change = r#"{"id":"doc","passage":"ligne 217 : ouvert","texte":"ligne 217 : réparé"}"#;
    let dit = appeler(&mut app, "glucose_ecrire", change);
    let attendu = long.replace("ligne 217 : ouvert", "ligne 217 : réparé");
    assert_eq!(texte_de(&app, "doc"), Some(attendu));
    assert!(dit.ecrire().len() < 400, "pas le texte : {}", dit.ecrire());
    let lu = appeler(&mut app, "glucose_lire", r#"{"ids":["doc"]}"#);
    let Some(Json::Liste(noeuds)) = lu.get("noeuds") else {
        panic!("{}", lu.ecrire())
    };
    assert_eq!(empreinte(&noeuds[0]), empreinte(&dit));
    assert!(app.store.undo());
    assert_eq!(texte_de(&app, "doc"), Some(long));
}

#[test]
fn passage_ia_un_refus_dit_pourquoi_et_n_ecrit_rien() {
    let (mut app, long) = un_long_noeud();
    for (arguments, mot) in [
        (r#"{"id":"doc","passage":"ouvert","texte":"x"}"#, "400 fois"),
        (r#"{"id":"doc","passage":"absent","texte":"x"}"#, "absent"),
        (r#"{"id":"doc","passage":"","texte":"x"}"#, "mot pour mot"),
        (
            r#"{"id":"doc","passage":["ligne 1 :"],"texte":"x"}"#,
            "est un texte",
        ),
        (
            r#"{"id":"doc","passage":"ligne 1 :","texte":"x","ajouter":true}"#,
            "l'un ou l'autre",
        ),
    ] {
        let refus = app.executer_pour_un_agent("glucose_ecrire", &args(arguments));
        assert!(refus.as_ref().is_err_and(|e| e.contains(mot)), "{refus:?}");
        assert_eq!(texte_de(&app, "doc").as_deref(), Some(long.as_str()));
    }
}
