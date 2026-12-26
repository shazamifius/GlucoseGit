//! 🐞 359, par les gestes de la main : une flèche tirée, une seconde acceptée, un bout rebranché.

use crate::app::GlucoseApp;
use crate::ui::question::Reponse;
use crate::ui::ActiveTool;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, MembraneMode};

/// Une étirée, un texte dedans, un autre à cheval sur son bord droit, un troisième loin dehors.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let mut m = Annotation::membrane("m", 0.0, 0.0, 600.0, 400.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Stretched;
    }
    let texte = |id: &str, x: f64, y: f64, l: f64| {
        let mut t = Annotation::text(id, x, y, "un texte");
        if let Annotation::Text { width, height, .. } = &mut t {
            (*width, *height) = (Some(l), Some(50.0));
        }
        t
    };
    let mut dedans = texte("dedans", 40.0, 60.0, 200.0);
    dedans.set_membrane_id(Some("m".into()));
    let b = app.store.active_board_mut().expect("un tableau");
    b.images.clear();
    b.annotations = vec![
        m,
        dedans,
        texte("bord", 560.0, 200.0, 300.0),
        texte("loin", 1_200.0, 600.0, 200.0),
    ];
    app.store.clear_selection();
    app.store.journal.clear();
    app
}

/// Trace une flèche à l'outil, du milieu d'un nœud au milieu d'un autre.
fn tracer(app: &mut GlucoseApp, de: &str, a: &str) {
    let (de, a) = (boite(app, de).center(), boite(app, a).center());
    app.ui.active_tool = ActiveTool::Arrow;
    assert!(app.place_with_tool(de.x, de.y));
    app.update_draw(a.x, a.y);
    app.finish_draw();
}

fn noeud<'a>(app: &'a GlucoseApp, id: &str) -> &'a Annotation {
    let b = app.store.active_board().expect("un tableau");
    (b.annotations.iter().find(|a| a.id() == id)).expect("un nœud")
}

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    noeud(app, id).rect().expect("une boîte")
}

fn dans_m(app: &GlucoseApp, id: &str) -> bool {
    noeud(app, id).membrane_id() == Some("m")
}

fn fleches(app: &GlucoseApp) -> Vec<String> {
    let b = app.store.active_board().expect("un tableau");
    (b.annotations.iter())
        .filter(|a| matches!(a, Annotation::Arrow { .. }))
        .map(|a| a.id().to_string())
        .collect()
}

/// **Tirée à la main, la flèche le fait entrer**, dans un sens comme dans l'autre ; un seul `Ctrl+Z` retire la flèche et le
/// rend dehors, un `Ctrl+Y` refait tout. Vers un nœud loin de la membrane, rien ne se range.
#[test]
fn bug_359_la_fleche_tiree_le_fait_entrer() {
    for (de, a, entre) in [
        ("bord", "dedans", true),
        ("dedans", "bord", true),
        ("loin", "dedans", false),
        ("bord", "loin", false),
    ] {
        let mut app = app();
        let cadre = boite(&app, "m");
        tracer(&mut app, de, a);
        assert_eq!(fleches(&app).len(), 1, "{de} → {a}");
        assert_eq!(dans_m(&app, "bord"), entre, "{de} → {a}");
        assert!(!dans_m(&app, "loin"), "{de} → {a}");
        assert_eq!(boite(&app, "m") != cadre, entre, "l'étirée l'entoure");
        assert!(app.store.undo());
        assert!(fleches(&app).is_empty() && !dans_m(&app, "bord"));
        assert_eq!(boite(&app, "m"), cadre);
        assert!(!app.store.can_undo(), "un seul geste");
        assert!(app.store.redo());
        assert_eq!(dans_m(&app, "bord"), entre);
    }
}

/// **La seconde flèche acceptée aussi** : le nœud reposé sur le bord après la première entre, d'un seul geste avec elle.
#[test]
fn bug_359_la_seconde_fleche_acceptee_le_fait_entrer() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let mut f = Annotation::arrow("f", 600.0, 220.0, 100.0, 80.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some("bord".into()), Some("dedans".into()));
    }
    app.store.add_annotation(&board, f);
    app.store.journal.clear();
    assert!(
        !dans_m(&app, "bord"),
        "une flèche posée sans la main ne range rien"
    );
    tracer(&mut app, "bord", "dedans");
    assert!(!dans_m(&app, "bord"), "la question d'abord");
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(fleches(&app).len(), 2);
    assert!(dans_m(&app, "bord"));
    assert!(app.store.undo());
    assert_eq!(fleches(&app).len(), 1);
    assert!(
        !dans_m(&app, "bord") && !app.store.can_undo(),
        "un seul geste"
    );
}

/// **Un bout rebranché aussi** ; le même bout reposé sur le nœud qu'il tenait déjà ne range rien.
#[test]
fn bug_359_un_bout_rebranche_le_fait_entrer() {
    for (tenait, entre) in [("loin", true), ("dedans", false)] {
        let mut app = app();
        let board = app.store.project.active_board_id.clone();
        let mut f = Annotation::arrow("f", 600.0, 220.0, 100.0, 80.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = &mut f
        {
            (*source_id, *target_id) = (Some("bord".into()), Some(tenait.into()));
        }
        app.store.add_annotation(&board, f);
        app.store.clear_selection();
        app.store.select_annotation("f".into(), false);
        app.store.journal.clear();
        let bout = {
            let b = app.store.active_board().expect("un tableau");
            let trace = glucose_core::arrow::path_in(noeud(&app, "f"), b).expect("un tracé");
            *trace.last().expect("son arrivée")
        };
        assert!(app.begin_arrow_bend(bout.0, bout.1), "le bout se prend");
        let vers = boite(&app, "dedans").center();
        app.update_bend(vers.x, vers.y);
        assert!(!dans_m(&app, "bord"), "rien avant le lâcher");
        app.finish_bend();
        assert_eq!(dans_m(&app, "bord"), entre, "le bout tenait à {tenait}");
        while app.store.undo() {}
        assert!(!dans_m(&app, "bord"));
    }
}
