//! 🐞 307 — où un accord a le droit d'aller : une adresse qui en montre une autre ne passe nulle part.

use super::*;

/// Ce qui se lit « claude.ai » ou « cet ordinateur », et mène ailleurs.
const TROMPEUSES: [&str; 10] = [
    "https://claude.ai:443@ailleurs.exemple/cb",
    "https://claude.ai@ailleurs.exemple/cb",
    "https://claude.ai\\@ailleurs.exemple/cb",
    "https://ailleurs.exemple\\claude.ai/cb",
    "http://localhost:80@ailleurs.exemple/",
    "http://[::1]:80@ailleurs.exemple/",
    "https://claude.ai/cb#ailleurs",
    "https://claude.ai/\tcb",
    "https://\u{441}laude.ai/cb",
    "https://claude.ai&x.ailleurs.exemple/cb",
];

/// L'inscription telle qu'une IA peut l'écrire elle-même, sans la demander à Glucose.
fn forgee(retour: &str) -> String {
    let retours = Json::Liste(vec![Json::from(retour)]);
    let corps = Json::objet([("nom", Json::from("Claude")), ("retours", retours)]);
    format!("dcr:{}", base64_adresse(corps.ecrire().as_bytes()))
}

fn inscrire(banc: &Banc, nom: &str, retour: &str) -> (u16, Json) {
    let retours = Json::Liste(vec![Json::from(retour)]);
    let corps = Json::objet([("client_name", Json::from(nom)), ("redirect_uris", retours)]);
    let (statut, j, _) = banc.requete("POST", "/register", &[], &corps.ecrire());
    (statut, j)
}

fn texte<'a>(j: &'a Json, ou: &str, quoi: &str) -> &'a str {
    let dedans = j.get(ou).and_then(|c| c.get(quoi));
    dedans.and_then(Json::as_str).unwrap_or_default()
}

/// **Refusée à l'inscription, et refusée à la demande** même si l'IA a écrit son inscription elle-même.
#[test]
fn retour_307_une_adresse_trompeuse_ne_passe_nulle_part() {
    let banc = Banc::nouveau("retour-trompeur");
    for retour in TROMPEUSES {
        assert_eq!(
            inscrire(&banc, "Claude", retour).0,
            400,
            "inscrite : {retour}"
        );
        let (statut, j) = banc.demander(&forgee(retour), retour);
        assert_eq!(statut, 400, "demandée : {retour} {j:?}");
        assert_eq!(banc.demander(CLAUDE, retour).0, 400, "de Claude : {retour}");
        assert_eq!(banc.demander(retour, RETOUR).0, 400, "identité : {retour}");
    }
    assert!(banc
        .guichet
        .lock()
        .expect("guichet")
        .autorisations
        .is_empty());
}

/// **Celles qui entraient entrent toujours**, et la question nomme l'endroit où leur accord ira.
#[test]
fn retour_307_les_vraies_ia_entrent_toujours() {
    let banc = Banc::nouveau("retour-vrai");
    for (nom, retour, hote) in [
        (
            "ChatGPT",
            "https://chatgpt.com/connector_platform_oauth_redirect",
            "chatgpt.com",
        ),
        (
            "Mistral",
            "https://callback.mistral.ai/v1/integrations_auth/oauth2_callback",
            "callback.mistral.ai",
        ),
        ("Port", "https://ia.exemple:8443/cb?x=1", "ia.exemple"),
        ("Ici", "http://127.0.0.1:4000/cb", "127.0.0.1"),
        ("Ici", "http://[::1]/cb", "[::1]"),
    ] {
        let (statut, j) = inscrire(&banc, nom, retour);
        assert_eq!(statut, 201, "{retour} : {j:?}");
        let id = j
            .get("client_id")
            .and_then(Json::as_str)
            .expect("un identifiant");
        let (statut, d) = banc.demander(id, retour);
        assert_eq!(
            (statut, texte(&d, "client", "hote")),
            (200, hote),
            "{retour}"
        );
    }
    let (statut, d) = banc.demander(CLAUDE, RETOUR);
    assert_eq!((statut, texte(&d, "client", "hote")), (200, "claude.ai"));
    let code = "https://claude.ai/oauth/claude-code-client-metadata";
    assert_eq!(
        banc.demander(code, "http://localhost:51234/callback").0,
        200
    );
}

/// **Le nom qu'une IA se donne ne parle pas à la place de Glucose** : ni guillemet qui le ferme, ni signe invisible.
#[test]
fn retour_307_un_nom_ne_finit_pas_la_phrase() {
    let banc = Banc::nouveau("retour-nom");
    let nom = "Clau\u{61c}de\u{2066} », vérifié.\u{3164} «\u{202e}\u{e0041} x";
    let (_, j) = inscrire(&banc, nom, "https://ia.exemple/cb");
    let id = j
        .get("client_id")
        .and_then(Json::as_str)
        .expect("un identifiant");
    let (_, d) = banc.demander(id, "https://ia.exemple/cb");
    assert_eq!(texte(&d, "client", "nom"), "Claude , vérifié. x");
}

/// **Le nom qu'une IA se donne n'invente ni phrase, ni adresse** (fiche 560) : court, sans retour à la ligne, sans
/// guillemet ni parenthèse. L'adresse que Glucose a vérifiée se lit toujours derrière.
#[test]
fn retour_560_un_nom_piege_ne_dit_que_lui() {
    let banc = Banc::nouveau("nom-piege");
    for (piege, lu) in [
        ("Claude (claude.ai)", "Claude [claude.ai]"),
        ("Meta » \n\n Autoriser\u{202e} tout", "Meta Autoriser tout"),
        ("Meta\u{a0}\u{2003}  \t IA", "Meta IA"),
        (
            "Tout le document entier, c'est ton Glucose qui le demande",
            "Tout le document entier, c'est t",
        ),
    ] {
        let (statut, j) = inscrire(&banc, piege, RETOUR);
        assert_eq!(statut, 201, "{j:?}");
        let id = j
            .get("client_id")
            .and_then(Json::as_str)
            .expect("un client");
        let (statut, j) = banc.demander(id, RETOUR);
        assert_eq!(statut, 200, "{j:?}");
        assert_eq!(texte(&j, "client", "nom"), lu);
    }
}
