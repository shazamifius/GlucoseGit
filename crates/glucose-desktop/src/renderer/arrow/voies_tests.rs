//! **🐞 140 — deux flèches forcées dans le même couloir** n'ont aucun trait commun, telles que
//! le rendu les lit (fiche 381).

use crate::app::GlucoseApp;
use glucose_core::types::Annotation;

type Point = (f64, f64);

fn carte(id: &str, (x, y): (f64, f64), (w, h): (f64, f64)) -> Annotation {
    let mut a = Annotation::text(id, x, y, "carte");
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(w), Some(h));
    }
    a
}

fn fleche(id: &str, de: &str, vers: &str) -> Annotation {
    let mut f = Annotation::arrow(id, 0.0, 0.0, 1.0, 1.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some(de.into()), Some(vers.into()));
    }
    f
}

/// « s » à gauche, « t » et « u » à droite, « o » en travers : les deux flèches passent
/// au-dessus de « o », par ses deux mêmes coins.
fn application() -> GlucoseApp {
    application_avec(Vec::new())
}

/// La même scène, et ces nœuds de plus.
fn application_avec(de_plus: Vec<Annotation>) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    for a in [
        carte("s", (0.0, 0.0), (100.0, 60.0)),
        carte("t", (600.0, 0.0), (100.0, 60.0)),
        carte("u", (600.0, 60.0), (100.0, 60.0)),
        carte("o", (250.0, -20.0), (100.0, 260.0)),
        fleche("vers-t", "s", "t"),
        fleche("vers-u", "s", "u"),
    ]
    .into_iter()
    .chain(de_plus)
    {
        app.store.add_annotation(&board, a);
    }
    app.store.clear_selection();
    app.store.journal.clear();
    app.une_image_sans_fenetre((1200, 800));
    app
}

fn chemin(app: &GlucoseApp, id: &str) -> Vec<Point> {
    let board = app.store.active_board().expect("un tableau");
    let fleche = (board.annotations.iter())
        .find(|a| a.id() == id)
        .expect("la flèche");
    glucose_core::arrow::path_with(fleche, noeuds_du_rendu(app)).expect("un chemin")
}

/// Le tableau tel que le rendu le lit pour tracer une flèche.
fn noeuds_du_rendu(app: &GlucoseApp) -> super::NoeudsDuRendu<'_> {
    super::NoeudsDuRendu {
        vues: &[],
        board: app.store.active_board().expect("un tableau"),
        index: Some(&app.renderer.spatial_hash),
        typographie: &app.renderer.typography,
        math: &app.renderer.math,
        contournement: Some(app.renderer.contournement()),
    }
}

/// Deux segments portés par la même droite qui se chevauchent : un trait commun.
fn trait_commun(a: &[Point], b: &[Point]) -> bool {
    let croix = |u: Point, v: Point| u.0 * v.1 - u.1 * v.0;
    a.windows(2).any(|s| {
        let l = (s[1].0 - s[0].0).hypot(s[1].1 - s[0].1);
        let u = ((s[1].0 - s[0].0) / l, (s[1].1 - s[0].1) / l);
        let le_long = |p: Point| u.0 * p.0 + u.1 * p.1;
        let sur = |p: Point| croix(u, (p.0 - s[0].0, p.1 - s[0].1)).abs() < 0.5;
        b.windows(2).any(|t| {
            let (a0, a1) = (le_long(s[0]), le_long(s[1]));
            let (b0, b1) = (le_long(t[0]), le_long(t[1]));
            let commun = a0.max(a1).min(b0.max(b1)) - a0.min(a1).max(b0.min(b1));
            sur(t[0]) && sur(t[1]) && commun > 0.5
        })
    })
}

/// **Sa capture du 16/12** : deux flèches qui contournent le même bloc. Le rendu les montre
/// chacune sur sa voie — aucun trait commun —, toutes deux toujours au-dessus de « o », sans le
/// toucher, et le même tracé à chaque lecture.
#[test]
fn bug_140_deux_fleches_du_meme_couloir_se_montrent_chacune_sur_sa_voie() {
    let app = application();
    let (t, u) = (chemin(&app, "vers-t"), chemin(&app, "vers-u"));
    for c in [&t, &u] {
        assert!(c.len() >= 4, "elle contourne « o » : {c:?}");
        let sur_o: Vec<&Point> = (c.iter())
            .filter(|p| (200.0..400.0).contains(&p.0))
            .collect();
        let dessus = sur_o.len() == 2 && sur_o.iter().all(|p| p.1 < -20.0);
        assert!(dessus, "par-dessus « o », sans le toucher : {c:?}");
    }
    assert!(!trait_commun(&t, &u), "{t:?}\n{u:?}");
    assert_eq!((chemin(&app, "vers-t"), chemin(&app, "vers-u")), (t, u));
}

/// **Le bloc se déplace** : les deux chemins changent, leurs voies suivent — jamais l'écart
/// d'un chemin d'avant posé sur un chemin neuf.
#[test]
fn bug_140_un_chemin_qui_change_retrouve_sa_voie() {
    let mut app = application();
    let avant = chemin(&app, "vers-t");
    let board = app.store.project.active_board_id.clone();
    app.store.select_annotation("o".into(), false);
    app.store.move_selected(&board, 0.0, 30.0);
    app.store.clear_selection();
    app.une_image_sans_fenetre((1200, 800));
    let (t, u) = (chemin(&app, "vers-t"), chemin(&app, "vers-u"));
    assert_ne!(t, avant, "le chemin a changé");
    assert!(!trait_commun(&t, &u), "{t:?}\n{u:?}");
}

/// **🐞 146 — le contrôleur des agents juge ce que l'écran dessine** (fiche 382) : trois flèches
/// au-dessus de « o », chacune sur sa voie ; `glucose_verifier` n'y voit aucune superposition, et
/// chacun de ses tracés est celui du rendu.
#[test]
fn bug_146_le_controleur_juge_les_traces_de_l_ecran() {
    use glucose_core::store::agents::TOLERANCE_DES_TRACES;
    let app = application_avec(vec![
        carte("v", (600.0, 120.0), (100.0, 60.0)),
        fleche("vers-v", "s", "v"),
    ]);
    let board = app.store.project.active_board_id.clone();
    let juges = app.store.traces_juges(&board).expect("les tracés jugés");
    assert_eq!(juges.len(), 3);
    let tableau = app.store.active_board().expect("un tableau");
    for (id, juge) in &juges {
        let fleche = (tableau.annotations.iter()).find(|a| a.id() == id);
        let morceaux =
            fleche.and_then(|f| glucose_core::arrow::morceaux_with(f, noeuds_du_rendu(&app)));
        let dessine = glucose_core::arrow::trace::aplatir(
            &morceaux.expect("des morceaux"),
            TOLERANCE_DES_TRACES,
        );
        assert!(juge.len() >= 4, "{id} contourne « o » : {juge:?}");
        assert_eq!(*juge, dessine, "{id}");
    }
    let constat = app.store.verifier_le_tableau(&board).expect("le constat");
    assert!(constat.superpositions.is_empty(), "{constat:?}");
}

/// **Une flèche retirée ne garde pas sa voie** : les deux qui restent se montrent comme le
/// contrôleur les juge, sur deux voies et non sur trois. La flèche du bord : retirer celle du
/// milieu laisse les deux autres là où elles étaient.
#[test]
fn bug_146_une_fleche_retiree_rend_sa_voie() {
    use glucose_core::store::agents::TOLERANCE_DES_TRACES;
    let mut app = application_avec(vec![
        carte("v", (600.0, 120.0), (100.0, 60.0)),
        fleche("vers-v", "s", "v"),
    ]);
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &["vers-t"]);
    app.une_image_sans_fenetre((1200, 800));
    let tableau = app.store.active_board().expect("un tableau");
    for (id, juge) in app.store.traces_juges(&board).expect("les tracés jugés") {
        let fleche = (tableau.annotations.iter()).find(|a| a.id() == id);
        let morceaux =
            fleche.and_then(|f| glucose_core::arrow::morceaux_with(f, noeuds_du_rendu(&app)));
        let dessine = glucose_core::arrow::trace::aplatir(
            &morceaux.expect("des morceaux"),
            TOLERANCE_DES_TRACES,
        );
        assert_eq!(juge, dessine, "{id}");
    }
}
