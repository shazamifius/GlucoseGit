//! Ce qui manquait à une IA qui range (fiche 593) : plusieurs déplacements d'un coup, une largeur ou un mode changés sans
//! redire le texte, et les discussions avec le dernier qui y a parlé.

use super::*;
use glucose_core::types::MembraneMode;

fn poser(app: &mut GlucoseApp, id: &str, x: f64) {
    let a = format!(r#"{{"id":"{id}","texte":"Le texte de {id}.","x":{x},"y":0}}"#);
    appeler(app, "glucose_poser_texte", &a);
}

fn refus(app: &mut GlucoseApp, nom: &str, a: &str) -> String {
    match app.executer_pour_un_agent(nom, &args(a)) {
        Ok(r) => panic!("{a} : {}", r.ecrire()),
        Err(e) => e,
    }
}

/// **Une seule entrée d'annulation, et la réponse dit où chacun a fini**, sa membrane comprise. Un seul nœud garde la forme
/// d'avant.
#[test]
fn mcp_593_plusieurs_deplacements_en_un_geste() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","x":5000,"y":0}"#,
    );
    poser(&mut app, "a", 0.0);
    poser(&mut app, "b", 1000.0);
    let avant = app.store.undo_depth();
    let r = appeler(
        &mut app,
        "glucose_deplacer",
        r#"{"noeuds":[{"id":"a","x":1000,"y":0},{"id":"b","dans":"m"}]}"#,
    );
    assert_eq!(app.store.undo_depth(), avant + 1);
    let dits = r.get("noeuds").and_then(Json::as_liste).expect("deux");
    assert_eq!(nombre(&dits[0], &["place", "x"]), 1000.0);
    assert_eq!(dits[0].get("membrane"), Some(&Json::Nul));
    assert_eq!(dits[1].get("membrane"), Some(&Json::from("m")));
    let seul = appeler(&mut app, "glucose_deplacer", r#"{"id":"a","x":0,"y":0}"#);
    assert_eq!(nombre(&seul, &["place", "x"]), 0.0);
    for a in [
        r#"{"id":"a"}"#,
        r#"{"id":"a","x":3}"#,
        r#"{"noeuds":[]}"#,
        r#"{"noeuds":["a"]}"#,
        r#"{"x":0,"y":0}"#,
    ] {
        refus(&mut app, "glucose_deplacer", a);
    }
}

/// **La largeur change sans que le texte se redise** ; un post-it reste un post-it ; un nœud neuf sans texte est refusé.
#[test]
fn mcp_593_la_largeur_sans_le_texte() {
    let mut app = GlucoseApp::new();
    let long = "Une phrase qui revient. ".repeat(40);
    appeler(
        &mut app,
        "glucose_poser_texte",
        &format!(r#"{{"id":"t","texte":"{long}","x":0,"y":0}}"#),
    );
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"p","texte":"Une note","post_it":true,"x":3000,"y":0}"#,
    );
    let avant = app
        .store
        .project
        .annotation(&board(&app), "t")
        .map(Annotation::bounds);
    let r = appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"t","largeur":900}"#,
    );
    assert_eq!(texte_de(&app, "t").as_deref(), Some(long.as_str()));
    assert_eq!(nombre(&r, &["boite", "largeur"]), 900.0);
    let hauteur = nombre(&r, &["boite", "hauteur"]);
    assert!(
        hauteur < avant.expect("là").height,
        "plus large, moins haut"
    );
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"p","largeur":300}"#,
    );
    let p = app.store.project.annotation(&board(&app), "p");
    assert!(matches!(p, Some(Annotation::Sticky { text, .. }) if text == "Une note"));
    let e = refus(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"neuf","largeur":300}"#,
    );
    assert!(e.contains("texte"), "{e}");
}

/// **Minimiser, étirer**, dans le geste de la pose ; un mode inconnu est refusé, et rien ne se pose.
#[test]
fn mcp_593_le_mode_d_une_membrane() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","titre":"M","x":0,"y":0}"#,
    );
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"t","texte":"Dedans.","dans":"m"}"#,
    );
    let avant = app.store.undo_depth();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","mode":"minimisee"}"#,
    );
    assert_eq!(app.store.mode_de("m"), Some(MembraneMode::Minimized));
    assert_eq!(app.store.undo_depth(), avant + 1);
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","mode":"etiree"}"#,
    );
    assert_eq!(app.store.mode_de("m"), Some(MembraneMode::Stretched));
    let titre = app
        .store
        .project
        .annotation(&board(&app), "m")
        .and_then(Annotation::own_text);
    assert_eq!(titre.as_deref(), Some("M"));
    refus(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"n","mode":"classique"}"#,
    );
    assert!(app.store.project.annotation(&board(&app), "n").is_none());
}

/// Étirée, elle contient aussitôt ce qu'elle porte.
#[test]
fn mcp_593_etiree_elle_contient_ce_qu_elle_porte() {
    let mut app = GlucoseApp::new();
    let b = board(&app);
    // Minimisée, elle garde son cadre quoi qu'elle porte : la pose n'y touche pas, seul le mode l'agrandit.
    let mut m = Annotation::membrane("m", 0.0, 0.0, 300.0, 300.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    app.store.add_annotation(&b, m);
    let mut t = Annotation::text("t", 900.0, 900.0, "Loin.");
    t.set_membrane_id(Some("m".into()));
    app.store.add_annotation(&b, t);
    app.store
        .update_annotation(&b, "t", |a| a.set_membrane_id(Some("m".into())));
    let r = appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","mode":"etiree"}"#,
    );
    let boite = |id: &str| app.store.project.annotation(&b, id).expect(id).bounds();
    assert!(boite("m").contains_rect(boite("t")));
    assert_eq!(nombre(&r, &["boite", "largeur"]), boite("m").width);
}

/// **Les discussions, la plus récente d'abord, et le dernier mot de chacune.** Un nœud seul n'en est pas une ; aucun texte
/// entier ne se lit.
#[test]
fn mcp_593_les_discussions() {
    let mut app = GlucoseApp::new();
    let b = board(&app);
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","x":0,"y":0,"largeur":3000,"hauteur":3000}"#,
    );
    let ia = |app: &mut GlucoseApp, nom: &str, a: &str| {
        app.signer_du_nom_de("une IA", |app| appeler(app, nom, a));
        app.consigner();
    };
    for (question, x) in [("q1", 100.0), ("q2", 5000.0)] {
        let texte = format!("La question {question}. Et sa suite, qu'on ne lit pas.");
        app.store
            .add_annotation(&b, Annotation::text(question, x, 100.0, texte));
        app.consigner();
    }
    app.store
        .update_annotation(&b, "q1", |a| a.set_membrane_id(Some("m".into())));
    ia(
        &mut app,
        "glucose_repondre",
        r#"{"a":"q1","id":"r1","texte":"Oui."}"#,
    );
    ia(
        &mut app,
        "glucose_repondre",
        r#"{"a":"q2","id":"r2","texte":"Non."}"#,
    );
    let r = appeler(&mut app, "glucose_lire", r#"{"niveau":"fils"}"#);
    let fils = r.get("fils").and_then(Json::as_liste).expect("des fils");
    assert_eq!(fils.len(), 2, "{}", r.ecrire());
    let dit = r.ecrire();
    assert!(
        !dit.contains("qu'on ne lit pas") && dit.contains("La question q1."),
        "{dit}"
    );
    assert!(r.get("noeuds").is_none() && r.get("tableaux").is_none());
    let dernier = fils[0].get("dernier").expect("le dernier mot");
    let par = dernier.get("ecrit").and_then(|e| e.get("par"));
    assert!(par.expect("sa main").ecrire().contains("une IA"), "{dit}");
    // Celui qui a parlé le dernier passe devant, dans les deux sens.
    for (reponse, question) in [("r1", "q1"), ("r2", "q2"), ("r1", "q1")] {
        let avant = crate::persist::now_millis();
        while crate::persist::now_millis() <= avant {
            std::hint::spin_loop();
        }
        let encore = format!(r#"{{"id":"{reponse}","texte":" Encore.","ajouter":true}}"#);
        ia(&mut app, "glucose_ecrire", &encore);
        let r = appeler(&mut app, "glucose_lire", r#"{"niveau":"fils"}"#);
        let fils = r.get("fils").and_then(Json::as_liste).expect("des fils");
        let premier = fils[0].get("premier").and_then(|p| p.get("id"));
        assert_eq!(premier, Some(&Json::from(question)));
    }
    let seuls = appeler(&mut app, "glucose_lire", r#"{"niveau":"fils","dans":"m"}"#);
    let fils = seuls
        .get("fils")
        .and_then(Json::as_liste)
        .expect("des fils");
    assert_eq!(fils.len(), 1);
    assert_eq!(
        fils[0].get("premier").and_then(|p| p.get("id")),
        Some(&Json::from("q1"))
    );
}

/// **DEPLACER-3 — place et taille en un appel** : le texte prend la hauteur de ce qu'il dit à sa largeur, la membrane celle
/// qu'on lui donne, et un seul retour rend tout.
#[test]
fn mcp_594_un_rangement_en_un_appel() {
    let mut app = GlucoseApp::new();
    let long = "Une phrase qui revient. ".repeat(40);
    let pose = |id: &str, y: f64| {
        format!(r#"{{"id":"{id}","texte":"{long}","x":0,"y":{y},"largeur":300}}"#)
    };
    appeler(&mut app, "glucose_poser_texte", &pose("t", 0.0));
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","x":5000,"y":0}"#,
    );
    let (b, pas) = (
        app.store.project.active_board_id.clone(),
        app.store.undo_depth(),
    );
    let avant = app.store.project.boards.clone();
    appeler(
        &mut app,
        "glucose_deplacer",
        r#"{"noeuds":[{"id":"t","x":8100,"y":100,"dans":"m","largeur":900},{"id":"m","x":8000,"y":0,"largeur":1200,"hauteur":700}]}"#,
    );
    let boite =
        |app: &GlucoseApp, id: &str| app.store.project.annotation(&b, id).expect(id).bounds();
    let (t, m) = (boite(&app, "t"), boite(&app, "m"));
    assert_eq!((t.left, t.top, t.width), (8100.0, 100.0, 900.0));
    assert_eq!(
        (m.left, m.top, m.width, m.height),
        (8000.0, 0.0, 1200.0, 700.0)
    );
    // La même largeur, demandée par l'autre outil, donne la même hauteur.
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"t","largeur":900}"#,
    );
    assert_eq!(boite(&app, "t").height, t.height);
    assert_eq!(
        app.store.undo_depth(),
        pas + 1,
        "la même largeur ne change rien"
    );
    assert!(app.store.undo());
    assert_eq!(app.store.project.boards, avant);
}
