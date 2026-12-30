//! **INTERNET-1, par les outils** (fiche 559) : ce qu'une IA d'internet a écrit est marqué pour toute autre IA
//! qui le lit, par chaque outil qui rend du texte — déplacé, corrigé, copié, le document rouvert.

use crate::agents::json::Json;
use crate::agents::outils::Portee;
use crate::agents::protocole::Appel;
use crate::app::GlucoseApp;
use crate::persist::disque::tests::{application, dossier, image_suivante, rouvrir};

const MARQUE: &str = "écrit par une IA d'internet";

fn appeler(app: &mut GlucoseApp, client: &str, outil: &str, arguments: &str) -> Json {
    let appel = Appel {
        nom: outil.into(),
        arguments: Json::lire(arguments).expect("du JSON"),
        client: client.into(),
        portee: Portee::MACHINE,
        id: Json::Nul,
        moderne: true,
    };
    let fait = app.executer_dans_sa_portee(&appel);
    app.consigner();
    fait.unwrap_or_else(|e| panic!("{outil} {arguments} : {e}"))
}

/// Les nœuds marqués de cette liste, et les autres.
fn marques(j: &Json, liste: &str) -> (Vec<String>, Vec<String>) {
    let l = j.get(liste).and_then(Json::as_liste).expect(liste);
    let id = |n: &Json| {
        n.get("id")
            .and_then(Json::as_str)
            .unwrap_or("?")
            .to_string()
    };
    let marque = |n: &&Json| {
        let m = n.get("internet").and_then(Json::as_str);
        m.is_some_and(|m| m.starts_with(MARQUE))
    };
    let (oui, non): (Vec<&Json>, Vec<&Json>) = l.iter().partition(marque);
    let noms = |v: Vec<&Json>| {
        let mut noms: Vec<String> = v.into_iter().map(id).collect();
        noms.sort();
        noms
    };
    (noms(oui), noms(non))
}

/// Meta écrit « a » dans une membrane, avec un domaine ; l'utilisateur le corrige, le sort de là et le copie.
/// Chaque épreuve a son dossier : elles se jouent ensemble.
fn document(nom: &str) -> (GlucoseApp, std::path::PathBuf, String) {
    let d = dossier(nom);
    let chemin = d.join("carnet.glucose");
    let mut app = application(&d);
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.save_to(chemin.clone());
    let ia = "claude-code";
    appeler(
        &mut app,
        ia,
        "glucose_poser_membrane",
        r#"{"id":"m","titre":"Missions"}"#,
    );
    appeler(
        &mut app,
        ia,
        "glucose_poser_texte",
        r#"{"id":"b","texte":"Une pluie d'ici.","dans":"m","domaines":[{"nouveau":"eau"}]}"#,
    );
    appeler(
        &mut app,
        "Meta (meta.ai)",
        "glucose_poser_texte",
        r#"{"id":"a","texte":"Une pluie de là-bas.","dans":"m","domaines":[{"domaine":"eau"}]}"#,
    );
    let ici = app.store.project.active_board_id.clone();
    app.store.ecrire_le_texte(&ici, "a", "Une pluie corrigée.");
    app.store.update_annotation(&ici, "a", |a| {
        a.set_membrane_id(None);
        a.translate(3000.0, 0.0);
    });
    let avant: Vec<String> = ids(&app);
    app.store.clear_selection();
    app.store.select_annotation("a".into(), false);
    app.copy_selection(false);
    app.suivre_les_echanges(true);
    app.paste_from_clipboard();
    app.suivre_les_echanges(true);
    image_suivante(&mut app);
    let copie = ids(&app).into_iter().find(|id| !avant.contains(id));
    (app, chemin, copie.expect("une copie"))
}

fn ids(app: &GlucoseApp) -> Vec<String> {
    let b = app.store.board(&app.store.project.active_board_id);
    b.expect("là")
        .annotations
        .iter()
        .map(|a| a.id().to_string())
        .collect()
}

#[test]
fn internet_1_chaque_outil_marque_ce_qui_vient_d_internet() {
    let (app, chemin, copie) = document("internet-1-marque");
    let d = chemin.parent().expect("son dossier").to_path_buf();
    let mut siens = vec!["a".to_string(), copie];
    siens.sort();
    let d_ici = vec!["b".to_string()];
    drop(app);
    let mut app = rouvrir(&d, &chemin);
    let ia = "claude-code";
    for (outil, arguments, liste) in [
        ("glucose_lire", r#"{"cherche":"pluie"}"#, "noeuds"),
        ("glucose_chercher", r#"{"cherche":"pluie"}"#, "resultats"),
        ("glucose_domaines", r#"{"domaine":"eau"}"#, "noeuds"),
    ] {
        let lu = appeler(&mut app, ia, outil, arguments);
        assert_eq!(
            marques(&lu, liste),
            (siens.clone(), d_ici.clone()),
            "{outil}"
        );
    }
    let lu = appeler(&mut app, ia, "glucose_quoi_de_neuf", r#"{"depuis":0}"#);
    let (oui, non) = marques(&lu, "noeuds");
    assert_eq!(oui, siens, "quoi de neuf");
    assert!(non.contains(&"b".to_string()));
    // La table les nomme à part, une fois, avec ce que cela veut dire.
    let lu = appeler(&mut app, ia, "glucose_lire", r#"{"niveau":"table"}"#);
    let marque = lu.get("internet").and_then(Json::as_str);
    assert!(marque.is_some_and(|m| m.starts_with(MARQUE)));
    let nommes = lu.get("d_internet").and_then(Json::as_liste);
    let mut nommes: Vec<_> = (nommes.expect("nommés").iter())
        .filter_map(Json::as_str)
        .collect();
    nommes.sort_unstable();
    assert_eq!(nommes, siens);
    // Elle, elle sait ce qu'elle a écrit.
    let lu = appeler(
        &mut app,
        "Meta (meta.ai)",
        "glucose_lire",
        r#"{"cherche":"pluie"}"#,
    );
    assert!(marques(&lu, "noeuds").0.is_empty());
}

/// L'histoire marque ses gestes et ses écrits, pas ceux des autres.
#[test]
fn internet_1_l_histoire_marque_ses_gestes_et_ses_ecrits() {
    let (mut app, _, _) = document("internet-1-histoire");
    for client in ["Meta (meta.ai)", "claude-code"] {
        appeler(
            &mut app,
            client,
            "glucose_noter",
            r#"{"texte":"Fais ceci."}"#,
        );
    }
    let lu = appeler(&mut app, "claude-code", "glucose_histoire", "{}");
    let gestes = lu
        .get("gestes")
        .and_then(Json::as_liste)
        .expect("des gestes");
    let mut ecrits = 0;
    for g in gestes {
        let ecrits_du_geste = g
            .get("ecrits")
            .and_then(Json::as_liste)
            .expect("ses écrits");
        for x in std::iter::once(g).chain(ecrits_du_geste) {
            let auteur = x.get("auteur").and_then(Json::as_str).expect("un auteur");
            let marque = x.get("internet").is_some();
            assert_eq!(marque, auteur.contains("Meta"), "{}", x.ecrire());
        }
        ecrits += ecrits_du_geste.len();
    }
    assert_eq!(ecrits, 2);
}
