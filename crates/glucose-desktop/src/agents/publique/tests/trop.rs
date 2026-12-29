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
            patience: banc.patience,
            coupee: &Default::default(),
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

/// 🐞 436 — sans clé, un corps qui passe quelques kilo-octets ne se lit pas : chacun de ceux-ci est bien fait, et
/// recevrait une autre réponse s'il était lu.
#[test]
fn trop_436_sans_cle_un_corps_trop_long_ne_se_lit_pas() {
    let banc = Banc::nouveau("trop-lourd");
    let inscription = |blancs: usize| {
        let bourre = " ".repeat(blancs);
        format!(r#"{{"redirect_uris":["{ICI}"],"client_name":"une IA"{bourre}}}"#)
    };
    let poster = |chemin: &str, corps: &str| banc.requete("POST", chemin, &[], corps).0;
    assert_eq!(poster("/register", &inscription(0)), 201);
    // Une inscription bavarde (des logos, des conditions, des clés) passe encore.
    assert_eq!(poster("/register", &inscription(12 << 10)), 201);
    for chemin in [
        "/register",
        "/authorize/demande",
        "/authorize/attente",
        "/token",
    ] {
        assert_eq!(poster(chemin, &inscription(16 << 10)), 413, "{chemin}");
    }
    // La porte MCP, elle, demande la clé d'abord, quelle que soit la taille.
    assert_eq!(poster("/mcp", &inscription(16 << 10)), 401);
}

/// 🐞 436 — ceux qui n'ont pas de clé n'occupent jamais toutes les places : une IA qui a la sienne passe.
#[test]
fn trop_436_sans_cle_on_ne_prend_pas_toutes_les_places() {
    let places = super::super::lien::Places::default();
    let sans: Vec<_> = (0..16).filter_map(|_| places.prendre(true)).collect();
    assert_eq!(sans.len(), 4);
    let avec: Vec<_> = (0..16).filter_map(|_| places.prendre(false)).collect();
    assert_eq!(avec.len(), 12, "un refus ne garde pas de place");
    drop(sans);
    assert!(
        places.prendre(true).is_some(),
        "une place lâchée se reprend"
    );
}
