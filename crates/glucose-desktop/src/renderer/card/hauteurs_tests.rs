//! L'index aux boîtes montrées (🐞 215) : ce qui dépasse se voit, arrête une flèche, et ne se
//! mesure qu'une fois.

use crate::app::GlucoseApp;
use glucose_core::arrow::Noeuds;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, BoardImage};

/// `n` textes côte à côte, en `y = 0`, de quarante lignes dans une boîte de 40 : ils dépassent.
fn app(n: usize) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    let tableau = app.store.project.active_board_id.clone();
    for k in 0..n {
        let mut long = Annotation::text(
            format!("t{k}"),
            k as f64 * 1200.0,
            0.0,
            "ligne\n\n".repeat(40),
        );
        if let Annotation::Text { width, height, .. } = &mut long {
            // Large : sa page (√2 fois sa largeur) descend plus loin que la zone regardée.
            (*width, *height) = (Some(900.0), Some(40.0));
        }
        app.store.add_annotation(&tableau, long);
    }
    app
}

/// Les noms de ce qui touche cette zone, comme le dessin et la main les demandent.
fn dans(app: &mut GlucoseApp, zone: (f64, f64, f64, f64)) -> Vec<String> {
    let rangs = app.renderer.rangs_du_present(&app.store, zone);
    let board = app.store.active_board().expect("un tableau");
    (rangs.iter())
        .filter_map(|&r| glucose_core::quadtree::noeud_au_rang(board, r))
        .map(|n| n.id().to_string())
        .collect()
}

/// À plus d'une cellule de l'index sous la boîte enregistrée : rien d'autre ne l'y range.
const LOIN: (f64, f64, f64, f64) = (100.0, 1100.0, 120.0, 1120.0);

/// **Un texte se voit par la seule partie qui dépasse**.
#[test]
fn bug_215_la_partie_qui_depasse_est_dans_l_index() {
    let mut app = app(1);
    let bas = {
        app.renderer.sync_spatial_index(&app.store);
        let board = app.store.active_board().expect("un tableau");
        let noeuds = app.renderer.noeuds_du_rendu(board);
        noeuds
            .boite_montree(&board.annotations[0])
            .expect("un texte")
            .bottom()
    };
    assert!(bas > LOIN.3, "le cas n'est pas exercé : {bas}");
    assert_eq!(dans(&mut app, LOIN), ["t0"]);
    assert!(dans(&mut app, (100.0, bas + 5.0, 120.0, bas + 20.0)).is_empty());
    assert!(
        dans(&mut app, (1000.0, 1100.0, 1020.0, 1120.0)).is_empty(),
        "à côté"
    );
}

/// **Une flèche contourne ce qui dépasse** : l'obstacle se trouve dans une zone loin sous la boîte.
#[test]
fn bug_215_ce_qui_depasse_arrete_une_fleche() {
    let mut app = app(1);
    app.renderer.sync_spatial_index(&app.store);
    let board = app.store.active_board().expect("un tableau");
    let mut trouves = Vec::new();
    let zone = Rect::new(LOIN.0, LOIN.1, 20.0, 20.0);
    (app.renderer.noeuds_du_rendu(board)).obstacles(zone, &mut trouves);
    assert_eq!(trouves.len(), 1);
    assert!(trouves[0].bottom() > LOIN.3, "à la hauteur montrée");
}

/// **Seul un texte neuf ou changé se mesure** : les autres sont déjà à leur hauteur.
#[test]
fn bug_215_seul_un_texte_neuf_se_mesure() {
    let mut app = app(3);
    app.renderer.sync_spatial_index(&app.store);
    let avant = app.renderer.mises_en_page.mesures.get();
    let tableau = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&tableau, Annotation::text("neuf", 0.0, 9000.0, "x"));
    app.renderer.sync_spatial_index(&app.store);
    assert_eq!(app.renderer.mises_en_page.mesures.get() - avant, 1);
    assert_eq!(dans(&mut app, LOIN), ["t0"]);
}

/// **Un mur arrête aussi ce que l'index range** : rien sous la photo verrouillée.
#[test]
fn bug_215_l_index_s_arrete_au_mur() {
    let mut app = app(1);
    let sous_le_mur = |app: &mut GlucoseApp| {
        app.renderer.sync_spatial_index(&app.store);
        let index = &app.renderer.spatial_hash;
        index.query_rect_ranks(LOIN.0, LOIN.1, LOIN.2, LOIN.3, 0.0)
    };
    assert_eq!(sous_le_mur(&mut app).len(), 1, "sans mur, il y descend");
    let tableau = app.store.project.active_board_id.clone();
    let mut mur = BoardImage::new("mur", 150.0, 350.0, 400.0, 100.0);
    mur.locked = true;
    app.store.add_image(&tableau, mur);
    assert!(sous_le_mur(&mut app).is_empty());
}
