//! 🐞 375 : redire à un nœud la place qu'il a déjà, ou une seule de ses mesures, ne déplace personne.

use super::*;
use glucose_core::geometry::Rect;

/// Une mère trop serrée pour le titre de sa première fille ; la seconde, dont le titre monte sur la première ; une note sous
/// ce titre. Comme `relais` le 26/12.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = board(&app);
    let titree = |id: &str, r: Rect, dans: Option<&str>| {
        let mut m = Annotation::membrane(id, r.left, r.top, r.width, r.height);
        if let Annotation::Membrane { text, .. } = &mut m {
            *text = Some(format!("Le titre de {id}"));
        }
        m.set_membrane_id(dans.map(str::to_string));
        m
    };
    let mut note = Annotation::text("note", 300.0, 9200.0, "Sous le titre.");
    note.set_membrane_id(Some("mere".into()));
    let la = app.store.project.boards.iter_mut().find(|t| t.id == b);
    la.expect("le tableau").annotations = vec![
        titree("mere", Rect::new(0.0, 6000.0, 4541.0, 13_400.0), None),
        titree(
            "dessus",
            Rect::new(53.0, 6159.0, 4408.0, 2600.0),
            Some("mere"),
        ),
        titree(
            "grande",
            Rect::new(53.0, 9400.0, 4407.0, 9900.0),
            Some("mere"),
        ),
        note,
    ];
    app
}

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    (app.store.boite_d_un_noeud(&board(app), id)).expect("le nœud")
}

/// **Une membrane, une hauteur seule** : son bord du haut ne monte pas. **Sa place redite** : elle y reste, une note aussi.
#[test]
fn rester_596_redire_une_mesure_ne_deplace_personne() {
    let mut app = app();
    let ids = ["mere", "dessus", "grande", "note"];
    // La note prend d'abord la hauteur de son texte.
    let note = r#"{"id":"note","texte":"Sous le titre.","x":300,"y":9200}"#;
    appeler(&mut app, "glucose_poser_texte", note);
    let avant = ids.map(|id| boite(&app, id));
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"mere","hauteur":13500}"#,
    );
    assert_eq!(
        boite(&app, "mere"),
        Rect {
            height: 13_500.0,
            ..avant[0]
        }
    );
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"mere","x":0,"y":6000,"hauteur":13400}"#,
    );
    appeler(
        &mut app,
        "glucose_poser_membrane",
        // Arrondie, comme une IA la redit.
        &format!(r#"{{"id":"grande","x":53,"y":{}}}"#, avant[2].top.round()),
    );
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"note","texte":"Sous le titre.","x":300,"y":9200}"#,
    );
    let ici = ids.map(|id| boite(&app, id));
    assert_eq!(ici[..3], avant[..3]);
    // Là où il l'a posée : le premier appel lui redisait déjà sa place.
    assert_eq!((ici[3].left, ici[3].top), (300.0, 9200.0));
}

/// **Celui qui grandit chez lui écarte ses voisins** : une membrane par sa seule hauteur, un texte par ses mots, au tableau et
/// dans une membrane, qui les suit.
#[test]
fn rester_596_ce_qui_grandit_ecarte_ses_voisins() {
    let mut app = GlucoseApp::new();
    for a in [
        r#"{"id":"m","x":5000,"y":0,"largeur":800,"hauteur":400}"#,
        r#"{"id":"mere","x":8000,"y":0,"largeur":1400,"hauteur":1400}"#,
        r#"{"id":"f","dans":"mere","x":8100,"y":100,"largeur":800,"hauteur":400}"#,
    ] {
        appeler(&mut app, "glucose_poser_membrane", a);
    }
    for a in [
        r#"{"id":"sous-m","texte":"Dessous.","x":5100,"y":430}"#,
        r#"{"id":"sous-f","dans":"mere","texte":"Dessous.","x":8200,"y":540}"#,
        r#"{"id":"t","texte":"Court.","x":12000,"y":0}"#,
        r#"{"id":"sous-t","texte":"Dessous.","x":12000,"y":150}"#,
    ] {
        appeler(&mut app, "glucose_poser_texte", a);
    }
    for id in ["m", "f"] {
        let a = format!(r#"{{"id":"{id}","hauteur":1300}}"#);
        appeler(&mut app, "glucose_poser_membrane", &a);
    }
    let long = "Une phrase qui revient. ".repeat(60);
    let a = format!(r#"{{"id":"t","texte":"{long}"}}"#);
    appeler(&mut app, "glucose_poser_texte", &a);
    for (grand, sous) in [("m", "sous-m"), ("f", "sous-f"), ("t", "sous-t")] {
        let (g, v) = (boite(&app, grand), boite(&app, sous));
        assert!(g.height > 300.0, "{grand} a grandi : {g:?}");
        assert!(!g.overlaps(v), "{grand} {g:?} sur {sous} {v:?}");
    }
    assert!(boite(&app, "mere").contains_rect(boite(&app, "sous-f")));
    // Seule dans la sienne, elle change de place sans grandir : rien d'autre ne fait suivre la mère.
    for a in [
        r#"{"id":"mere-2","x":20000,"y":0,"largeur":1400,"hauteur":700}"#,
        r#"{"id":"seule","dans":"mere-2","x":20100,"y":100,"largeur":800,"hauteur":400}"#,
        r#"{"id":"seule","dans":"mere-2","x":21200,"y":100}"#,
    ] {
        appeler(&mut app, "glucose_poser_membrane", a);
    }
    let (mere, seule) = (boite(&app, "mere-2"), boite(&app, "seule"));
    assert_eq!((seule.left, seule.top), (21_200.0, 100.0));
    assert!(mere.contains_rect(seule), "{mere:?} sans {seule:?}");
}
