//! « Disposer en colonnes » joué sur le vrai `GlucoseApp` : la commande, le geste, le refus.

use crate::agents::json::Json;
use crate::app::GlucoseApp;
use crate::commandes::Commande;
use glucose_core::geometry::Rect;

/// Une membrane qui porte six textes empilés, posés comme par un agent.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    // La carte d'accueil prendrait la place voulue.
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["welcome-card"]);
    let poser = |app: &mut GlucoseApp, outil: &str, a: &str| {
        let a = Json::lire(a).expect("JSON");
        app.executer_pour_un_agent(outil, &a).expect("posé");
    };
    poser(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","titre":"Eau","x":0,"y":0}"#,
    );
    for i in 0..6 {
        let a = format!(r#"{{"id":"p{i}","texte":"Le paragraphe {i}.","dans":"m"}}"#);
        poser(&mut app, "glucose_poser_texte", &a);
    }
    app.store.journal.clear();
    app
}

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = app.store.project.active_board_id.clone();
    app.store.project.annotation(&b, id).expect(id).bounds()
}

/// **La commande range la membrane choisie en un seul geste**, et `Ctrl+Z` la rend telle qu'elle était.
#[test]
fn colonnes_1_la_commande_range_et_se_defait() {
    let mut app = app();
    let avant = app.store.project.clone();
    let haute = boite(&app, "m");
    assert!(haute.height > haute.width, "empilée : {haute:?}");
    app.store.select_annotation("m".to_string(), false);
    assert!(app.executer(Commande::DisposerEnColonnes));
    let rangee = boite(&app, "m");
    assert!(
        rangee.width > rangee.height,
        "en colonnes, plus large que haute : {rangee:?}"
    );
    assert_eq!(app.store.undo_depth(), 1, "un seul geste");
    assert!(app.store.undo());
    assert_eq!(app.store.project, avant);
}

/// **Un nœud choisi range la membrane qui le porte** ; ce qui n'est dans aucune membrane ne range rien,
/// et n'écrit rien.
#[test]
fn colonnes_1_un_noeud_choisi_range_sa_membrane() {
    let mut app = app();
    app.store.select_annotation("p0".to_string(), false);
    assert_eq!(app.store.membranes_de_la_selection(), ["m"]);
    app.executer(Commande::DisposerEnColonnes);
    assert_eq!(app.store.undo_depth(), 1, "sa membrane est rangée");
    let b = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &b,
        glucose_core::types::Annotation::text("seul", 90000.0, 0.0, "Hors de tout."),
    );
    app.store.clear_selection();
    app.store.select_annotation("seul".to_string(), false);
    app.store.journal.clear();
    let avant = app.store.project.clone();
    app.executer(Commande::DisposerEnColonnes);
    assert_eq!(app.store.project, avant, "rien ne bouge");
    assert_eq!(app.store.undo_depth(), 0, "rien ne s'écrit");
}

/// **Rien de choisi : tout le tableau** (fiche 488), offert au clic droit sur le vide, en un geste ; entré dans une membrane,
/// elle seule.
#[test]
fn colonnes_6_rien_de_choisi_range_le_tableau() {
    let mut app = app();
    app.store.clear_selection();
    let b = app.store.project.active_board_id.clone();
    let loin = glucose_core::types::Annotation::text("seul", 90000.0, 0.0, "Hors de tout.");
    app.store.add_annotation(&b, loin);
    app.store.clear_selection();
    app.store.journal.clear();
    let places = |app: &GlucoseApp| ["m", "p0", "p5", "seul"].map(|id| boite(app, id));
    let avant = places(&app);
    let m = boite(&app, "m");
    assert!(app.s_applique(Commande::DisposerEnColonnes));
    assert!(app.executer(Commande::DisposerEnColonnes));
    let (n, p) = (boite(&app, "m"), boite(&app, "p5"));
    assert_eq!(
        (n.width, n.height),
        (m.width, m.height),
        "elle reste entière"
    );
    let dedans = |m: Rect, p: Rect| (p.left - m.left, p.top - m.top);
    assert_eq!(dedans(n, p), dedans(m, avant[2]), "son dedans aussi");
    assert!(
        boite(&app, "seul").left < 5000.0,
        "il est revenu près d'elle"
    );
    assert_eq!(app.store.undo_depth(), 1, "un seul geste");
    assert!(app.store.undo());
    // La vue, elle, reste où elle a cadré : elle n'est pas du geste.
    assert_eq!(places(&app), avant);

    app.store.focus = Some("m".to_string());
    app.executer(Commande::DisposerEnColonnes);
    assert_eq!(boite(&app, "seul").left, 90000.0, "hors de la membrane");
    assert_ne!(boite(&app, "m"), m, "elle seule est rangée");
}

/// **Un lecteur l'apprend, une fois** : ni le tableau ni sa vue ne bougent (LECTEUR-1).
#[test]
fn colonnes_9_un_lecteur_garde_sa_vue() {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    let loin = glucose_core::types::Annotation::text("seul", 90000.0, 0.0, "Hors de tout.");
    app.store.add_annotation(&b, loin);
    app.store.clear_selection();
    assert!(app.store.rejoindre("c9", false, 1));
    let avant = app.store.project.clone();
    app.executer(Commande::DisposerEnColonnes);
    assert_eq!(app.store.project, avant);
    assert!(!app.vol.en_cours(), "sa vue reste");
    let dits = app.store.partage.as_ref().map(|p| p.defaits_au_lecteur);
    assert_eq!(dits, Some(1));
}
