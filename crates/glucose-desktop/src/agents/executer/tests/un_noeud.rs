//! **Les gestes d'un seul nœud, pour une IA** : les siens et pas d'autres, du dernier au premier, bornés, même effacé.

use super::{appeler, args};
use crate::agents::json::Json;
use crate::agents::protocole::Appel;
use crate::app::GlucoseApp;
use crate::epreuve::Dossier;

/// Une application, et des gestes sur deux textes : `a` est posé, `b` aussi, `a` est récrit, `b` retiré, `a` déplacé.
fn des_gestes(dossier: &Dossier) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.habiter(dossier);
    for (outil, arguments) in [
        (
            "glucose_poser_texte",
            r#"{"id":"a","texte":"Un.\nDeux.\nTrois.","x":0,"y":0}"#,
        ),
        (
            "glucose_poser_texte",
            r#"{"id":"b","texte":"À part.","x":2000,"y":0}"#,
        ),
        (
            "glucose_ecrire",
            r#"{"id":"a","texte":"Un.\nDEUX.\nTrois."}"#,
        ),
        ("glucose_retirer", r#"{"ids":["b"]}"#),
        ("glucose_deplacer", r#"{"id":"a","x":0,"y":5000}"#),
    ] {
        appeler(&mut app, outil, arguments);
        app.consigner();
    }
    app
}

fn liste<'a>(j: &'a Json, cle: &str) -> &'a [Json] {
    match j.get(cle) {
        Some(Json::Liste(l)) => l,
        _ => panic!("pas de « {cle} » : {j:?}"),
    }
}

/// Ce que chaque geste a fait, dans l'ordre rendu.
fn faits(j: &Json) -> Vec<&str> {
    (liste(j, "gestes").iter())
        .filter_map(|g| g.get("fait")?.as_str())
        .collect()
}

fn nombre(j: &Json, cle: &str) -> Option<f64> {
    j.get(cle).and_then(Json::as_f64)
}

#[test]
fn un_noeud_1_ses_gestes_et_pas_les_autres() {
    let dossier = Dossier::nouveau("un-noeud-1");
    let mut app = des_gestes(&dossier);
    let a = appeler(&mut app, "glucose_histoire", r#"{"noeud":"a"}"#);
    let siens = faits(&a);
    assert_eq!(siens[1..], ["change", "pose"], "{a:?}");
    assert!(["deplace", "retouche"].contains(&siens[0]), "{a:?}");
    assert_eq!(nombre(&a, "total"), Some(3.0));
    assert!(a.get("suite").is_none() && a.get("deja_la").is_none());
    let change = &liste(&liste(&a, "gestes")[1], "changements")[0];
    let dit = |cle| change.get(cle).and_then(Json::as_str);
    assert_eq!(
        (nombre(change, "ligne"), dit("avant"), dit("apres")),
        (Some(2.0), Some("Deux."), Some("DEUX."))
    );

    // Effacé, il se retrouve sous son nom, avec ce qu'il disait.
    let b = appeler(&mut app, "glucose_histoire", r#"{"noeud":"b","nombre":1}"#);
    assert_eq!(faits(&b), ["retire"]);
    assert_eq!(
        liste(&b, "gestes")[0].get("texte").and_then(Json::as_str),
        Some("À part.")
    );
    let rien = app.executer_pour_un_agent("glucose_histoire", &args(r#"{"noeud":"zz"}"#));
    assert!(rien.is_err_and(|e| e.contains("zz")));
}

/// **Page après page** : au nombre comme au poids, « suite » reprend juste après, et rien ne manque ni ne se redit.
#[test]
fn un_noeud_2_la_suite_reprend_ou_l_on_s_est_arrete() {
    let dossier = Dossier::nouveau("un-noeud-2");
    let mut app = des_gestes(&dossier);
    // Des lignes toutes changées une à une : chaque geste pèse le tiers d'une réponse.
    let ligne = |k: usize| format!("{k} {}", "mot ".repeat(900));
    let mut lignes: Vec<String> = (0..20).map(ligne).collect();
    for k in 0..12 {
        lignes[k] = ligne(100 + k);
        let texte = Json::objet([
            ("id", Json::from("a")),
            ("texte", Json::texte(lignes.join("\n"))),
        ]);
        appeler(&mut app, "glucose_ecrire", &texte.ecrire());
        app.consigner();
    }
    for demande in ["", r#","nombre":2"#] {
        let (mut rangs, mut pages, mut avant) = (Vec::new(), 0, String::new());
        loop {
            let j = appeler(
                &mut app,
                "glucose_histoire",
                &format!(r#"{{"noeud":"a"{demande}{avant}}}"#),
            );
            assert!(j.ecrire().len() < 30_000, "{}", j.ecrire().len());
            assert_eq!(nombre(&j, "total"), Some(15.0));
            rangs.extend(liste(&j, "gestes").iter().filter_map(|g| nombre(g, "rang")));
            pages += 1;
            let Some(suite) = nombre(&j, "suite") else {
                break;
            };
            avant = format!(r#","avant":{suite}"#);
        }
        assert!(pages > 2, "{pages} pages");
        assert_eq!(rangs.len(), 15, "{rangs:?}");
        assert!(rangs.windows(2).all(|r| r[0] > r[1]), "{rangs:?}");
    }
}

/// **La boucle n'attend pas** : l'appel servi répond d'un autre fil, la même chose que l'outil.
#[test]
fn un_noeud_3_la_reponse_vient_d_un_fil() {
    let dossier = Dossier::nouveau("un-noeud-3");
    let mut app = des_gestes(&dossier);
    let attendu = appeler(&mut app, "glucose_histoire", r#"{"noeud":"a"}"#);
    let appel = Appel {
        id: Json::Nul,
        nom: "glucose_histoire".into(),
        arguments: args(r#"{"noeud":"a"}"#),
        client: "proteo".into(),
        moderne: false,
        portee: Default::default(),
    };
    let (reponse, recue) = std::sync::mpsc::channel();
    app.un_noeud_pour_un_agent(crate::agents::Demande {
        appel,
        reponse,
        cle: None,
        sort: Default::default(),
    });
    let texte = recue
        .recv_timeout(std::time::Duration::from_secs(20))
        .expect("une réponse");
    let j = Json::lire(&texte).expect("du JSON");
    let dit = liste(j.get("result").expect("un résultat"), "content")[0]
        .get("text")
        .and_then(Json::as_str);
    assert_eq!(dit, Some(attendu.ecrire().as_str()));
}
