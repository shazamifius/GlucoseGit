//! La flèche en double (fiche 149 § 2) : la question au lâcher, et ses deux réponses.

use super::DEJA_RELIES;
use crate::app::GlucoseApp;
use crate::ui::question::Reponse;
use crate::ui::ActiveTool;
use glucose_core::types::Annotation;

/// Deux textes, « A » en (0, 0) et « B » en (600, 0), reliés par « f » de A à B ; et « C »
/// plus bas, que rien ne relie.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    for (id, x, y) in [("A", 0.0, 0.0), ("B", 600.0, 0.0), ("C", 0.0, 600.0)] {
        app.store
            .add_annotation(&board, Annotation::text(id, x, y, "un texte"));
    }
    let mut f = Annotation::arrow("f", 100.0, 20.0, 600.0, 20.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        *source_id = Some("A".into());
        *target_id = Some("B".into());
    }
    app.store.add_annotation(&board, f);
    app.store.clear_selection();
    app.store.journal.clear();
    app
}

/// Trace une flèche à l'outil, d'un point du monde à un autre.
fn tracer(app: &mut GlucoseApp, de: (f64, f64), a: (f64, f64)) {
    app.ui.active_tool = ActiveTool::Arrow;
    assert!(app.place_with_tool(de.0, de.1));
    app.update_draw(a.0, a.1);
    app.finish_draw();
}

fn fleches(app: &GlucoseApp) -> usize {
    app.store.active_board().map_or(0, |b| {
        b.annotations
            .iter()
            .filter(|a| matches!(a, Annotation::Arrow { .. }))
            .count()
    })
}

fn question(app: &GlucoseApp) -> Option<&str> {
    app.ui.question.as_ref().map(|(q, _)| q.titre.as_str())
}

#[test]
fn test_double_les_memes_bouts_posent_la_question_sans_rien_ecrire() {
    let mut app = app();
    tracer(&mut app, (20.0, 20.0), (620.0, 20.0));
    assert_eq!(question(&app), Some(DEJA_RELIES));
    let dit = app.ui.toast_message().unwrap_or_default();
    assert!(!dit.contains("Flèche"), "rien n'est ajouté : {dit}");
    assert_eq!(fleches(&app), 1, "la seconde attend la réponse");
    assert!(!app.store.can_undo(), "rien dans l'histoire");
}

/// **La flèche dit le geste qu'elle attend tant qu'elle est en main, et ce qu'elle a relié une fois lâchée** (🐞 567).
#[test]
fn fleche_567_elle_dit_son_geste_puis_ce_qu_elle_relie() {
    const CONSIGNE: &str = "Glisse d'un texte à l'autre";
    let mut app = app();
    let dit = |app: &mut GlucoseApp| {
        app.une_image_sans_fenetre((1200, 800));
        app.ui.toast_message().map(str::to_string)
    };
    app.ui.current_toast = None;
    assert_eq!(dit(&mut app), None, "aucun outil");
    app.ui.active_tool = ActiveTool::Arrow;
    assert_eq!(dit(&mut app).as_deref(), Some(CONSIGNE));
    // Elle reste, et la main passe à travers.
    let pose = (app.ui).pose_du_message((1200.0, 800.0), &app.store, &app.renderer.typography);
    let (x, y, l, h) = pose.expect("la consigne").pilule;
    let appui = Some(((x + l / 2.0, y + h / 2.0), (1200.0, 800.0)));
    let trouve = app.ui.un_geste(appui, &app.store, &app.renderer.typography);
    assert_eq!(trouve, None);
    assert_eq!(dit(&mut app).as_deref(), Some(CONSIGNE));
    app.ui.active_tool = ActiveTool::Text;
    assert_eq!(dit(&mut app), None, "un autre outil");
    let (sur_a, sur_c, vide) = ((20.0, 20.0), (20.0, 620.0), (2000.0, 2000.0));
    for (de, a, attendu) in [
        (sur_a, sur_a, "Rien de relié : glisse d'un texte à l'autre"),
        (sur_a, sur_c, "Flèche ajoutée"),
        (sur_a, vide, "Flèche posée, un bout dans le vide"),
        (vide, (2000.0, 2600.0), "Flèche posée, sans rien relier"),
    ] {
        tracer(&mut app, de, a);
        assert_eq!(app.ui.toast_message(), Some(attendu));
    }
    // Rien de posé : l'outil reste en main, et redit son geste dès que ce message est passé.
    tracer(&mut app, sur_a, sur_a);
    app.ui.current_toast = None;
    assert_eq!(dit(&mut app).as_deref(), Some(CONSIGNE));
}

#[test]
fn test_double_dans_l_autre_sens_aussi() {
    let mut app = app();
    tracer(&mut app, (620.0, 20.0), (20.0, 20.0));
    assert_eq!(question(&app), Some(DEJA_RELIES));
}

#[test]
fn test_double_annuler_choisit_l_ancienne() {
    let mut app = app();
    tracer(&mut app, (20.0, 20.0), (620.0, 20.0));
    app.repondre_a_la_question(Some(Reponse::Annuler));
    assert_eq!(fleches(&app), 1);
    let choisies: Vec<&str> = app.store.selected_arrows().iter().map(|a| a.id()).collect();
    assert_eq!(choisies, ["f"]);
}

#[test]
fn test_double_oui_trace_la_seconde_qu_un_ctrl_z_defait() {
    let mut app = app();
    tracer(&mut app, (20.0, 20.0), (620.0, 20.0));
    app.repondre_a_la_question(Some(Reponse::Oui));
    assert_eq!(fleches(&app), 2);
    let seconde = app.store.selected_arrows()[0].clone();
    assert!(
        matches!(&seconde, Annotation::Arrow { source_id: Some(s), target_id: Some(c), .. }
        if s == "A" && c == "B")
    );
    assert!(app.store.undo());
    assert_eq!(fleches(&app), 1, "un seul Ctrl+Z");
}

#[test]
fn test_double_d_autres_bouts_ne_demandent_rien() {
    let mut app = app();
    tracer(&mut app, (20.0, 20.0), (20.0, 620.0));
    assert_eq!(question(&app), None);
    assert_eq!(fleches(&app), 2);
}

/// Le milieu du tracé de cette flèche, tel que le rendu le dessine.
fn milieu(app: &GlucoseApp, id: &str) -> (f64, f64) {
    let board = app.store.active_board().expect("un tableau");
    let noeuds = crate::renderer::arrow::NoeudsDuRendu {
        vues: &[],
        board,
        index: None,
        typographie: &app.renderer.typography,
        math: &app.renderer.math,
        contournement: Some(app.renderer.contournement()),
    };
    let fleche = app
        .store
        .project
        .annotation(&board.id, id)
        .expect("la flèche");
    let morceaux = glucose_core::arrow::morceaux_with(fleche, noeuds).expect("un tracé");
    glucose_core::arrow::milieu_du_trace(&morceaux).expect("un milieu")
}

/// **La seconde passe à côté** (fiche 149 § 2) : les deux flèches s'écartent de part et d'autre
/// de leur ligne commune, et leurs étiquettes ne se chevauchent plus — posées au milieu du premier
/// morceau (la règle de Tauri), elles restent séparées de plus d'une pastille. Seule, la première
/// était droite.
#[test]
fn test_double_la_seconde_passe_a_cote_de_la_premiere() {
    let mut app = app();
    let seule = milieu(&app, "f");
    tracer(&mut app, (20.0, 20.0), (620.0, 20.0));
    app.repondre_a_la_question(Some(Reponse::Oui));
    let seconde = app.store.selected_arrows()[0].id().to_string();
    let (f, g) = (milieu(&app, "f"), milieu(&app, &seconde));
    let hauteur = glucose_core::arrow::HAUTEUR_DE_PASTILLE;
    assert!((f.1 - g.1).abs() > hauteur, "étiquettes à {f:?} et {g:?}");
    assert!(
        (f.1 - seule.1) * (g.1 - seule.1) < 0.0,
        "de part et d'autre de la ligne commune"
    );
}
