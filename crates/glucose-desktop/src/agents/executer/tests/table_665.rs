//! **Le tableau en une table** (fiche 665) : une ligne par nœud, sans les flèches, et bien moins de lettres que le sommaire.

use super::appeler;
use crate::agents::json::Json;
use crate::app::GlucoseApp;

/// Un tableau vide, puis une membrane et ses notes : la dernière nomme la première, dont une flèche va à la deuxième.
fn un_tableau() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    for (outil, arguments) in [
        (
            "glucose_poser_membrane",
            r#"{"id":"eau","titre":"Eau","x":0,"y":0}"#,
        ),
        (
            "glucose_poser_texte",
            r#"{"id":"note-1","texte":"L'eau mouille. Et puis elle sèche.","dans":"eau"}"#,
        ),
        (
            "glucose_poser_texte",
            r#"{"id":"note-2","texte":"Le feu.","x":5000,"y":0}"#,
        ),
        (
            "glucose_poser_texte",
            r#"{"id":"note-3","texte":"Voir `note-1`, note-1 encore, note-3 et l'eau ; pas note-12.","x":9000,"y":0}"#,
        ),
        (
            "glucose_relier",
            r#"{"id":"f-1","source":"note-1","cible":"note-2","relation":"contredit"}"#,
        ),
    ] {
        appeler(&mut app, outil, arguments);
    }
    // Les dates s'écrivent quand le geste se consigne, à chaque tour de boucle.
    app.consigner();
    app
}

/// La case de cette colonne, sur la ligne de ce nœud.
fn case(r: &Json, id: &str, colonne: &str) -> Json {
    let liste = |nom: &str| r.get(nom).and_then(Json::as_liste).expect("une liste");
    let rang = |nom: &str| {
        let la = |c: &Json| c.as_str() == Some(nom);
        liste("colonnes").iter().position(la).expect("une colonne")
    };
    let mut lignes = liste("lignes").iter().filter_map(Json::as_liste);
    let ligne = lignes.find(|l| l[rang("id")].as_str() == Some(id));
    ligne.expect("sa ligne")[rang(colonne)].clone()
}

#[test]
fn table_665_une_ligne_par_noeud() {
    let mut app = un_tableau();
    let r = appeler(&mut app, "glucose_lire", r#"{"niveau":"table"}"#);
    let lignes = r
        .get("lignes")
        .and_then(Json::as_liste)
        .expect("des lignes");
    assert_eq!(lignes.len(), 4, "la flèche n'a pas de ligne");
    let mot = |id: &str, colonne: &str| case(&r, id, colonne).as_str().unwrap_or("?").to_string();
    assert_eq!(mot("eau", "sorte"), "membrane");
    assert_eq!(mot("note-1", "membrane"), "eau");
    assert_eq!(mot("note-1", "debut"), "L'eau mouille.");
    assert_eq!(case(&r, "note-1", "taille").as_f64(), Some(34.0));
    assert_eq!(mot("note-1", "vers"), "note-2 (contredit)");
    assert_eq!(mot("note-2", "vers"), "");
    assert_eq!(
        mot("note-3", "cite"),
        "note-1",
        "une fois, sans lui-même, ni un mot qui est aussi un nom"
    );
    assert_eq!(mot("note-1", "ne"), mot("note-1", "le"));
    assert!(
        mot("note-1", "ne").contains('/'),
        "un jour : {}",
        mot("note-1", "ne")
    );
    assert!(!mot("note-1", "par").is_empty());
}

/// Le dernier écrit vient d'abord, et une flèche qui ne relie rien garde sa ligne.
#[test]
fn table_665_le_dernier_d_abord_et_rien_ne_se_tait() {
    let mut app = un_tableau();
    let b = app.store.project.active_board_id.clone();
    let libre = glucose_core::types::Annotation::arrow("libre", 0.0, 3000.0, 400.0, 3000.0);
    app.store.add_annotation(&b, libre);
    app.consigner();
    let par_date = app
        .store
        .journal
        .provenances
        .get_mut(&b)
        .expect("ses dates");
    for (id, le) in [
        ("libre", 1),
        ("note-1", 9),
        ("note-2", 5),
        ("note-3", 7),
        ("eau", 3),
    ] {
        par_date.get_mut(id).expect("sa date").le = le;
    }
    let r = appeler(&mut app, "glucose_lire", r#"{"niveau":"table"}"#);
    let lignes = r
        .get("lignes")
        .and_then(Json::as_liste)
        .expect("des lignes");
    let ids = lignes.iter().filter_map(|l| l.as_liste()?[0].as_str());
    assert_eq!(
        ids.collect::<Vec<_>>(),
        ["note-1", "note-3", "note-2", "eau", "libre"]
    );
}

/// « dans » la resserre ; des nœuds nommés se rendent en entier, comme à tout niveau.
#[test]
fn table_665_se_resserre_et_laisse_lire() {
    let mut app = un_tableau();
    let r = appeler(
        &mut app,
        "glucose_lire",
        r#"{"niveau":"table","dans":"eau"}"#,
    );
    assert_eq!(
        r.get("lignes").and_then(Json::as_liste).map(<[_]>::len),
        Some(2)
    );
    let r = appeler(
        &mut app,
        "glucose_lire",
        r#"{"niveau":"table","ids":["note-2"]}"#,
    );
    let noeuds = r.get("noeuds").and_then(Json::as_liste).expect("des nœuds");
    assert_eq!(
        noeuds[0].get("texte").and_then(Json::as_str),
        Some("Le feu.")
    );
}

/// **Deux fois plus légère que le sommaire**, au moins, dès que le tableau est grand.
#[test]
fn table_665_pese_moins_que_le_sommaire() {
    let mut app = un_tableau();
    for i in 0..60 {
        let note = format!(
            r#"{{"id":"long-{i}","texte":"Une idée parmi d'autres. Sa suite.","x":0,"y":{}}}"#,
            4000 + i * 300
        );
        appeler(&mut app, "glucose_poser_texte", &note);
        let fleche = format!(r#"{{"id":"g-{i}","source":"long-{i}","cible":"note-2"}}"#);
        appeler(&mut app, "glucose_relier", &fleche);
    }
    let poids = |app: &mut GlucoseApp, a: &str| appeler(app, "glucose_lire", a).ecrire().len();
    let sommaire = poids(&mut app, "{}");
    let table = poids(&mut app, r#"{"niveau":"table"}"#);
    assert!(table * 2 < sommaire, "{table} contre {sommaire}");
}

/// **Retirer dit qui nomme encore ce qui part** : la note 3 cite la note 1, personne ne cite la 2.
#[test]
fn retirer_664_dit_qui_nomme_encore_ce_qui_part() {
    let mut app = un_tableau();
    let r = appeler(&mut app, "glucose_retirer", r#"{"ids":["note-2"]}"#);
    assert!(r.get("encore_cites").is_none(), "personne ne la nomme");
    let r = appeler(
        &mut app,
        "glucose_retirer",
        r#"{"ids":["note-1","note-12"]}"#,
    );
    let cites = r.get("encore_cites").and_then(Json::as_liste);
    let [cite] = cites.expect("des citations") else {
        panic!("une seule : note-12 n'a jamais été là");
    };
    assert_eq!(cite.get("id").and_then(Json::as_str), Some("note-1"));
    let par = cite.get("par").and_then(Json::as_liste).expect("par qui");
    assert_eq!(par, [Json::from("note-3")]);
}
