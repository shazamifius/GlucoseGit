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
        r#"{"id":"grande","x":53,"y":9400}"#,
    );
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"note","texte":"Sous le titre.","x":300,"y":9200}"#,
    );
    let ici = ids.map(|id| boite(&app, id));
    assert_eq!(ici[..3], avant[..3]);
    assert_eq!((ici[3].left, ici[3].top), (avant[3].left, avant[3].top));
}
