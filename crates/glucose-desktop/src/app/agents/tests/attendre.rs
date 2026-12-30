//! MCP-ATTENDRE — une IA attend du neuf sans relire en boucle : sa réponse part au geste d'un autre, ou quand son temps passe.

use super::{app_et_boite, appeler, en_erreur};
use crate::agents::json::Json;
use crate::agents::Boite;
use crate::app::GlucoseApp;
use crate::epreuve::Dossier;
use glucose_core::store::journal::Main;
use std::sync::mpsc::Receiver;

/// Un document dans un fichier, où Nova et Protéo ont l'accord et où Nova vient d'agir.
fn nova_vient_d_agir(dossier: &Dossier) -> (GlucoseApp, Boite) {
    let (mut app, boite) = app_et_boite();
    app.habiter(dossier);
    for ia in ["nova", "proteo"] {
        app.lancement.agents.accords.insert(ia.into(), true);
    }
    fait(
        &mut app,
        Main::Agent("nova".into()),
        "glucose_poser_membrane",
        r#"{"id":"m","titre":"À moi"}"#,
    );
    (app, boite)
}

/// Un geste de cette main, écrit au fichier ; puis un tour de la boucle.
fn fait(app: &mut GlucoseApp, main: Main, outil: &str, arguments: &str) {
    app.store.journal.main = main;
    let arguments = Json::lire(arguments).expect("JSON");
    app.executer_pour_un_agent(outil, &arguments).expect(outil);
    app.store.journal.main = Main::Humain;
    app.consigner();
    app.suivre_les_agents();
}

fn attend(app: &mut GlucoseApp, boite: &Boite, arguments: &str) -> Receiver<String> {
    let reponse = appeler(boite, "nova", "glucose_quoi_de_neuf", arguments);
    app.suivre_les_agents();
    reponse
}

/// Les nœuds qu'une réponse dit.
fn dits(ligne: &str) -> bool {
    assert!(!en_erreur(ligne), "{ligne}");
    ligne.contains("\\\"id\\\"")
}

/// **Rien de neuf : pas de réponse, et rien à redessiner.** Le geste de l'humain la fait partir ; le sien, non.
#[test]
fn mcp_attendre_repond_au_geste_d_un_autre() {
    let dossier = Dossier::nouveau("mcp-attendre");
    let (mut app, boite) = nova_vient_d_agir(&dossier);
    let r = attend(&mut app, &boite, r#"{"attendre":600,"depuis":0}"#);
    assert!(r.try_recv().is_err(), "elle attend");
    let reste = app.attente_d_un_guet().expect("un réveil");
    assert!((590_000..=600_001).contains(&reste), "{reste} ms");
    fait(
        &mut app,
        Main::Agent("nova".into()),
        "glucose_poser_texte",
        r#"{"id":"sien","texte":"De moi."}"#,
    );
    assert!(r.try_recv().is_err(), "son propre geste ne la réveille pas");
    fait(
        &mut app,
        Main::Humain,
        "glucose_poser_texte",
        r#"{"id":"h","texte":"Ma réponse."}"#,
    );
    let ligne = r.try_recv().expect("le geste d'un autre la fait partir");
    assert!(dits(&ligne) && ligne.contains("Ma réponse."), "{ligne}");
    assert_eq!(app.attente_d_un_guet(), None, "plus personne n'attend");
}

/// **Un auteur, une membrane, un nœud** : le reste ne la réveille pas.
#[test]
fn mcp_attendre_ne_garde_que_ce_qu_elle_demande() {
    let dossier = Dossier::nouveau("mcp-attendre-tri");
    let (mut app, boite) = nova_vient_d_agir(&dossier);
    let par = attend(&mut app, &boite, r#"{"attendre":600,"par":"agent proteo"}"#);
    let dans = attend(&mut app, &boite, r#"{"attendre":600,"dans":"m"}"#);
    let ids = attend(&mut app, &boite, r#"{"attendre":600,"ids":["la"]}"#);
    fait(
        &mut app,
        Main::Humain,
        "glucose_poser_texte",
        r#"{"id":"ailleurs","texte":"Ailleurs.","x":9000,"y":9000}"#,
    );
    for r in [&par, &dans, &ids] {
        assert!(r.try_recv().is_err(), "rien de ce qu'elle demande");
    }
    fait(
        &mut app,
        Main::Humain,
        "glucose_poser_texte",
        r#"{"id":"dedans","texte":"Dedans.","dans":"m"}"#,
    );
    assert!(dans
        .try_recv()
        .is_ok_and(|l| l.contains("Dedans.") && !l.contains("Ailleurs.")));
    fait(
        &mut app,
        Main::Agent("proteo".into()),
        "glucose_poser_texte",
        r#"{"id":"la","texte":"Ici.","x":-9000,"y":0}"#,
    );
    for r in [&par, &ids] {
        assert!(r
            .try_recv()
            .is_ok_and(|l| l.contains("Ici.") && !l.contains("Dedans.")));
    }
}

/// **Son temps passé, elle répond vide** ; une durée qui n'en est pas une se refuse.
#[test]
fn mcp_attendre_a_une_fin() {
    let dossier = Dossier::nouveau("mcp-attendre-fin");
    let (mut app, boite) = nova_vient_d_agir(&dossier);
    let tout_de_suite = attend(&mut app, &boite, r#"{"attendre":0}"#);
    assert!(!dits(&tout_de_suite.try_recv().expect("répond")));
    let r = attend(&mut app, &boite, r#"{"attendre":0.05}"#);
    assert!(r.try_recv().is_err());
    std::thread::sleep(std::time::Duration::from_millis(60));
    app.suivre_les_agents();
    assert!(!dits(&r.try_recv().expect("son temps est passé")));
    let faux = attend(&mut app, &boite, r#"{"attendre":-1}"#);
    assert!(en_erreur(&faux.try_recv().expect("répond")));
}

/// **L'accord retiré pendant qu'elle attendait** : le geste d'après ne lui dit rien ; et qui l'attendait parti, elle s'oublie.
#[test]
fn mcp_attendre_repasse_par_l_accord() {
    let dossier = Dossier::nouveau("mcp-attendre-accord");
    let (mut app, boite) = nova_vient_d_agir(&dossier);
    let r = attend(&mut app, &boite, r#"{"attendre":600}"#);
    app.lancement.agents.accords.insert("nova".into(), false);
    fait(
        &mut app,
        Main::Humain,
        "glucose_poser_texte",
        r#"{"id":"h","texte":"Un secret."}"#,
    );
    let ligne = r.try_recv().expect("un refus");
    assert!(en_erreur(&ligne) && !ligne.contains("secret"), "{ligne}");
}

/// **Un autre document ouvert** : elle l'apprend, au lieu d'attendre des gestes qui n'y viendront pas.
#[test]
fn mcp_attendre_dit_qu_un_autre_document_s_ouvre() {
    let dossier = Dossier::nouveau("mcp-attendre-autre");
    let (mut app, boite) = nova_vient_d_agir(&dossier);
    let r = attend(&mut app, &boite, r#"{"attendre":600}"#);
    app.store.identite = "un autre".into();
    app.suivre_les_agents();
    assert!(en_erreur(&r.try_recv().expect("répond")));
}
