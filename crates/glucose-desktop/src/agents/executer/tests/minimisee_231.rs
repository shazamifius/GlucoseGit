//! **MCP-MINIMISEE-1** (🐞 231, fiche 484) : une IA apprend qu'une membrane tasse son contenu, par le chemin d'une IA.

use super::{appeler, board};
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use glucose_core::types::{Annotation, MembraneMode};

fn noeud(r: &Json, id: &str) -> Json {
    let noeuds = r.get("noeuds").and_then(Json::as_liste);
    (noeuds.expect("des nœuds").iter())
        .find(|n| n.get("id").and_then(Json::as_str) == Some(id))
        .cloned()
        .unwrap_or_else(|| panic!("{id} manque dans {}", r.ecrire()))
}

/// Une membrane « m » qui porte un texte bien plus loin que son bord.
fn tableau(voulu: MembraneMode) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = board(&app);
    let mut m = Annotation::membrane("m", 0.0, 0.0, 600.0, 400.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = voulu;
    }
    let mut loin = Annotation::text("loin", 3_000.0, 2_000.0, "Loin.");
    loin.set_membrane_id(Some("m".into()));
    let tableau = app.store.project.boards.iter_mut().find(|t| t.id == b);
    let tableau = tableau.expect("le tableau");
    tableau.annotations.clear();
    tableau.annotations.extend([m, loin]);
    app
}

/// Aux trois niveaux, sur la membrane et sur elle seule ; étirée, rien ne s'ajoute à la lecture.
#[test]
fn bug_231_les_trois_niveaux_disent_la_minimisee() {
    for niveau in ["sommaire", "complet", "plan"] {
        let a = format!(r#"{{"niveau":"{niveau}"}}"#);
        let r = appeler(&mut tableau(MembraneMode::Minimized), "glucose_lire", &a);
        let dit = noeud(&r, "m");
        assert_eq!(dit.get("minimisee"), Some(&Json::Bool(true)), "{niveau}");
        if niveau != "plan" {
            assert_eq!(noeud(&r, "loin").get("minimisee"), None, "{niveau}");
        }
        let r = appeler(&mut tableau(MembraneMode::Stretched), "glucose_lire", &a);
        assert!(!r.ecrire().contains("minimisee"), "{niveau}");
    }
}

/// Un texte posé par une IA dans une minimisée ne l'agrandit pas, et le contrôleur trouve le tableau propre.
#[test]
fn bug_231_poser_dedans_n_agrandit_pas_la_minimisee() {
    let mut app = tableau(MembraneMode::Minimized);
    let avant = noeud(&appeler(&mut app, "glucose_lire", "{}"), "m");
    let a = r#"{"id":"neuf","texte":"Neuf.","dans":"m"}"#;
    appeler(&mut app, "glucose_poser_texte", a);
    let r = appeler(&mut app, "glucose_lire", "{}");
    assert_eq!(noeud(&r, "m").get("boite"), avant.get("boite"));
    let membrane = noeud(&r, "neuf");
    assert_eq!(membrane.get("membrane").and_then(Json::as_str), Some("m"));
    let dit = appeler(&mut app, "glucose_verifier", "{}");
    assert_eq!(
        dit.get("propre"),
        Some(&Json::Bool(true)),
        "{}",
        dit.ecrire()
    );
}
