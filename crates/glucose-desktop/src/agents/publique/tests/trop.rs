//! 🐞 308 — la porte sous un flot de demandes : celle que l'utilisateur lit reste, et rien ne part sur le réseau pour rien.

use super::*;

const ICI: &str = "http://127.0.0.1:4000/cb";

/// Une IA inscrite par elle-même, de ce nom.
fn inscrite(nom: &str) -> String {
    let retours = Json::Liste(vec![Json::from(ICI)]);
    let corps = Json::objet([("nom", Json::from(nom)), ("retours", retours)]);
    format!("dcr:{}", base64_adresse(corps.ecrire().as_bytes()))
}

#[test]
fn trop_308_un_flot_ne_chasse_pas_celle_qu_il_lit_ni_n_arrete_la_vraie() {
    let banc = Banc::nouveau("trop");
    let qui = |b: &Banc| -> Vec<String> {
        let g = b.guichet.lock().expect("guichet");
        g.autorisations
            .iter()
            .map(|a| a.client.nom.clone())
            .collect()
    };
    let montrer = |b: &Banc, combien: usize| {
        let mut g = b.guichet.lock().expect("guichet");
        g.autorisations
            .iter_mut()
            .take(combien)
            .for_each(|a| a.posee = true);
    };
    // Celle qu'il lit, puis un flot : elle reste.
    assert_eq!(banc.demander(CLAUDE, RETOUR).0, 200);
    montrer(&banc, 1);
    for i in 0..20 {
        assert_eq!(banc.demander(&inscrite(&format!("n° {i}")), ICI).0, 200);
    }
    assert_eq!(qui(&banc).len(), 8);
    assert_eq!(qui(&banc)[0], "Claude");
    // Le flot d'abord, puis la vraie : elle entre.
    assert_eq!(banc.demander(&inscrite("la vraie"), ICI).0, 200);
    assert_eq!(qui(&banc)[7], "la vraie");
    // Toutes vues, leurs réponses en route : aucune ne cède.
    montrer(&banc, 8);
    let (statut, j) = banc.demander(&inscrite("de trop"), ICI);
    assert_eq!(statut, 503, "{j:?}");
    assert_eq!(qui(&banc)[7], "la vraie");
}

/// Le document d'identité se cherche sur le réseau : jamais pour une demande qu'on sait déjà refuser.
#[test]
fn trop_308_une_demande_mal_faite_ne_cherche_rien() {
    let banc = Banc::nouveau("trop-tot");
    let cherche = std::cell::Cell::new(0);
    let chercher = |a: &str| {
        cherche.set(cherche.get() + 1);
        chercher(a)
    };
    let defi = base64_adresse(&sha256(VERIFICATEUR.as_bytes()));
    let demander = |genre: &str, ressource: String, defi: &str| {
        let params = Json::objet([
            ("response_type", Json::from(genre)),
            ("client_id", Json::from(CLAUDE)),
            ("redirect_uri", Json::from(RETOUR)),
            ("code_challenge", Json::from(defi)),
            ("code_challenge_method", Json::from("S256")),
            ("resource", Json::from(ressource)),
        ]);
        let r = Requete {
            n: 1.0,
            methode: "POST".into(),
            chemin: "/authorize/demande".into(),
            entetes: Vec::new(),
            corps: params.ecrire(),
        };
        let c = Contexte {
            adresses: &banc.adresses,
            guichet: &banc.guichet,
            fichier: &banc.fichier,
            boite: &banc.boite,
            chercher: &chercher,
            maintenant: 1_800_000_000,
        };
        traiter(&r, &c).statut
    };
    assert_eq!(demander("token", banc.adresses.mcp(), &defi), 400);
    assert_eq!(
        demander("code", "https://autre.exemple/mcp".into(), &defi),
        400
    );
    assert_eq!(demander("code", banc.adresses.mcp(), "court"), 400);
    assert_eq!(cherche.get(), 0, "rien n'est parti");
    assert_eq!(demander("code", banc.adresses.mcp(), &defi), 200);
    assert_eq!(cherche.get(), 1);
}
