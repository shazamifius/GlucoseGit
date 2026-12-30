//! Un long texte posé sans largeur se lit (30/12) : 75 textes de Nova étaient nés larges de 240, hauts de 14 000.

use super::appeler;
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use glucose_core::store::pousser::LARGEUR_DE_LECTURE;
use glucose_core::types::DEFAULT_TEXT_CARD_WIDTH;

fn long() -> String {
    "Une phrase qui revient, comme en écrit une IA. ".repeat(100)
}

fn largeur(app: &GlucoseApp, id: &str) -> f64 {
    let b = &app.store.project.active_board_id;
    let a = app.store.project.annotation(b, id).expect("le texte");
    a.bounds().width
}

fn poser(app: &mut GlucoseApp, outil: &str, champs: &[(&'static str, Json)]) {
    let a = Json::objet(champs.iter().cloned());
    appeler(app, outil, &a.ecrire());
}

#[test]
fn mcp_largeur_un_long_texte_ne_nait_pas_etroit() {
    let mut app = GlucoseApp::new();
    let lu = long();
    let t =
        |id: &'static str, texte: &str| vec![("id", Json::from(id)), ("texte", Json::from(texte))];
    poser(
        &mut app,
        "glucose_poser_texte",
        &t("court", "Trois mots courts."),
    );
    poser(&mut app, "glucose_poser_texte", &t("long", &lu));
    assert_eq!(largeur(&app, "court"), DEFAULT_TEXT_CARD_WIDTH);
    assert_eq!(largeur(&app, "long"), LARGEUR_DE_LECTURE);
    let mut reponse = t("dit", &lu);
    reponse.push(("a", Json::from("court")));
    poser(&mut app, "glucose_repondre", &reponse);
    assert_eq!(largeur(&app, "dit"), LARGEUR_DE_LECTURE);
    // Dite, elle se garde ; et un texte récrit garde la sienne.
    let mut etroit = t("etroit", &lu);
    etroit.push(("largeur", Json::Nombre(200.0)));
    poser(&mut app, "glucose_poser_texte", &etroit);
    poser(&mut app, "glucose_poser_texte", &t("court", &lu));
    assert_eq!(largeur(&app, "etroit"), 200.0);
    assert_eq!(largeur(&app, "court"), DEFAULT_TEXT_CARD_WIDTH);
}

/// **Un rangement dit les textes trop étroits** de la membrane, celles qu'elle porte comprises, et n'en change aucun.
#[test]
fn mcp_disposer_dit_les_textes_trop_etroits() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","titre":"M"}"#,
    );
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"n","titre":"N","dans":"m"}"#,
    );
    for (id, dans, l) in [
        ("etroit", "n", 240.0),
        ("large", "m", 900.0),
        ("dehors", "", 240.0),
    ] {
        let mut champs = vec![
            ("id", Json::from(id)),
            ("texte", Json::from(long().as_str())),
            ("largeur", Json::Nombre(l)),
        ];
        if !dans.is_empty() {
            champs.push(("dans", Json::from(dans)));
        }
        poser(&mut app, "glucose_poser_texte", &champs);
    }
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"mot","texte":"Un mot.","dans":"m"}"#,
    );
    let dit = appeler(&mut app, "glucose_disposer", r#"{"dans":"m"}"#);
    let etroits = dit
        .get("etroits")
        .and_then(Json::as_liste)
        .expect("un texte étroit");
    assert_eq!(
        etroits.iter().filter_map(Json::as_str).collect::<Vec<_>>(),
        ["etroit"]
    );
    assert_eq!(largeur(&app, "etroit"), 240.0);
    poser(
        &mut app,
        "glucose_deplacer",
        &[
            ("id", Json::from("etroit")),
            ("largeur", Json::Nombre(LARGEUR_DE_LECTURE)),
        ],
    );
    let dit = appeler(&mut app, "glucose_disposer", r#"{"dans":"m"}"#);
    assert!(dit.get("etroits").is_none(), "{dit:?}");
}
