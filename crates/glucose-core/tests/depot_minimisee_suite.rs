//! **MEMB-DEPOT — la vue se conserve au dépôt** (fiche 278, tranche 1) : un nœud lâché sur une
//! membrane minimisée (ou qui en sort) garde sa TAILLE vraie et son CENTRE VU ; seule sa place
//! vraie change, dans le même geste que l'appartenance.

use glucose_core::membrane_space::{
    items_of_board, resolve_items, ResolveOptions, MARGE_DE_MEMBRANE,
};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, BoardImage, MembraneMode};

/// Une minimisée de 400×400 utiles (plus sa marge tout autour), son point fixe à l'origine, dont le contenu va jusqu'à 1 600
/// (k = 1/4), et une
/// photo libre au loin.
fn monde() -> (Store, String) {
    let mut s = Store::new("depot");
    let b = s.project.active_board_id.clone();
    if let Some(board) = s.active_board_mut() {
        board.annotations.clear();
        board.images.clear();
    }
    s.add_annotation(&b, Annotation::membrane("m", 0.0, 0.0, 1600.0, 1600.0));
    s.add_image(&b, BoardImage::new("coin", 0.0, 0.0, 40.0, 30.0));
    s.add_image(&b, BoardImage::new("loin", 1560.0, 1570.0, 40.0, 30.0));
    s.add_image(&b, BoardImage::new("libre", 3000.0, 0.0, 40.0, 30.0));
    let board = s.active_board_mut().expect("tableau");
    if let Some(Annotation::Membrane {
        mode,
        x,
        y,
        width,
        height,
        ..
    }) = board.annotations.iter_mut().find(|a| a.id() == "m")
    {
        // Son point fixe (le coin intérieur) à l'origine : elle recule d'une marge, en compte deux.
        let p = MARGE_DE_MEMBRANE;
        (*mode, *x, *y) = (MembraneMode::Minimized, -p, -p);
        (*width, *height) = (400.0 + 2.0 * p, 400.0 + 2.0 * p);
    }
    (s, b)
}

/// Centre vu et taille vraie de `id`.
fn vu(s: &Store, b: &str, id: &str) -> ((f64, f64), (f64, f64)) {
    let board = s
        .project
        .boards
        .iter()
        .find(|x| x.id == b)
        .expect("tableau");
    let r = resolve_items(
        &items_of_board(board),
        ResolveOptions {
            focused_membrane_id: None,
        },
    )
    .remove(id)
    .expect("résolu");
    let vrai = board.images.iter().find(|i| i.id == id).expect("image");
    (
        (r.x + r.width / 2.0, r.y + r.height / 2.0),
        (vrai.width, vrai.height),
    )
}

fn lacher(s: &mut Store, b: &str, dx: f64, dy: f64) {
    s.begin_live_edit();
    s.move_selected(b, dx, dy);
    s.rattacher_la_selection(b);
    s.end_live_edit();
}

fn proche(a: (f64, f64), b: (f64, f64)) {
    assert!(
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6,
        "{a:?} ≠ {b:?}"
    );
}

#[test]
fn test_depot_dans_une_minimisee_garde_le_centre_vu_et_la_taille() {
    let (mut s, b) = monde();
    let ((cx, cy), _) = vu(&s, &b, "libre");
    // On lâche son centre vu au milieu de la boîte minimisée : (300, 300).
    s.clear_selection();
    s.select_image("libre".to_string(), false);
    let avant = s.project.clone();
    lacher(&mut s, &b, 300.0 - cx, 300.0 - cy);
    let board = s
        .project
        .boards
        .iter()
        .find(|x| x.id == b)
        .expect("tableau");
    let libre = board
        .images
        .iter()
        .find(|i| i.id == "libre")
        .expect("image");
    assert_eq!(
        libre.membrane_id.as_deref(),
        Some("m"),
        "rangée dans la minimisée"
    );
    let (centre, taille) = vu(&s, &b, "libre");
    proche(centre, (300.0, 300.0));
    proche(taille, (40.0, 30.0));
    let vrai = (libre.x, libre.y);
    // k = 1/4 à l'étendue près (marge de la boîte) : la place vraie reste dans le contenu.
    assert!(
        (vrai.0 - 1200.0).abs() < 15.0 && (vrai.1 - 1200.0).abs() < 15.0,
        "{vrai:?}"
    );

    assert!(s.undo());
    assert!(
        s.project == avant,
        "un seul Ctrl+Z rend appartenance ET place"
    );
}

#[test]
fn test_la_sortie_d_une_minimisee_garde_le_centre_vu() {
    let (mut s, b) = monde();
    s.clear_selection();
    s.select_image("coin".to_string(), false);
    s.begin_live_edit();
    // Assez loin pour que son centre vu sorte de la boîte, même au plancher de l'échelle (0,08).
    s.move_selected(&b, 6000.0, 0.0);
    // Le centre vu au moment du lâcher : le nœud compte encore dans le contenu.
    let (avant, _) = vu(&s, &b, "coin");
    s.rattacher_la_selection(&b);
    s.end_live_edit();
    let board = s
        .project
        .boards
        .iter()
        .find(|x| x.id == b)
        .expect("tableau");
    let coin = board.images.iter().find(|i| i.id == "coin").expect("image");
    assert_eq!(coin.membrane_id, None, "libre dehors");
    let (centre, taille) = vu(&s, &b, "coin");
    proche(centre, avant);
    proche(taille, (40.0, 30.0));
    // Libre, sa place vraie EST son centre vu (une image est ancrée par son centre).
    proche((coin.x, coin.y), avant);
}
