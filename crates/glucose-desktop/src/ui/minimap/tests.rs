//! La minimap lisible (🐞 67, fiche 297) : chaque nœud y laisse sa marque, les membranes leur
//! couleur.

use super::*;
use glucose_core::types::Annotation;
use tiny_skia::Pixmap;

fn tableau(n: usize) -> Store {
    let mut store = Store::new("test");
    let board = store.project.boards.first_mut().expect("tableau");
    let mut m = Annotation::membrane("m", 0.0, 0.0, 14_000.0, 10_000.0);
    if let Annotation::Membrane { color, .. } = &mut m {
        *color = Some("#3b82f6".into());
    }
    board.annotations.push(m);
    for i in 0..n {
        let (x, y) = (
            500.0 + (i % 6) as f64 * 2_200.0,
            500.0 + (i / 6) as f64 * 2_200.0,
        );
        board
            .annotations
            .push(Annotation::text(format!("t{i}"), x, y, "un texte"));
    }
    store
}

fn dessinee(store: &Store, theme: &Theme) -> (Pixmap, MinimapBounds) {
    let mut pixmap = Pixmap::new(1_440, 900).expect("pixmap");
    pixmap.fill(Color::from_rgba8(0, 0, 0, 255));
    let mut cache = None;
    render_minimap(
        &mut pixmap.as_mut(),
        store,
        theme,
        (1_440.0, 900.0),
        (1.0, (0.0, 0.0)),
        &mut cache,
    );
    let mb = layout_minimap(store, 1_440.0, 900.0, 1.0, (0.0, 0.0)).expect("minimap");
    (pixmap, mb)
}

/// N textes donnent N marques claires, et la membrane garde sa couleur autour d'elles.
#[test]
fn minimap_1_n_noeuds_donnent_n_marques_et_la_membrane_sa_couleur() {
    let theme = Theme::dark();
    let n = 18;
    let store = tableau(n);
    let (pixmap, mb) = dessinee(&store, &theme);
    let board = store.active_board().expect("tableau");
    let clair = |x: f32, y: f32| {
        let p = pixmap.pixel(x as u32, y as u32).expect("dans le pixmap");
        // L'arrondi de la composition peut ajouter un niveau.
        [p.red(), p.green(), p.blue()]
            .iter()
            .all(|c| c.abs_diff(0xe6) <= 2)
    };
    let marques = board
        .annotations
        .iter()
        .filter(|a| matches!(a, Annotation::Text { .. }))
        .filter(|a| {
            let (x, y, w, h) = place_dans_la_carte(&mb, a.rect().expect("boîte"), 6.0, 3.0);
            clair(x + w / 2.0, y + h / 2.0)
        })
        .count();
    assert_eq!(marques, n, "chaque texte laisse sa marque claire");
    // Un point de la membrane sans texte : sa teinte bleue, pas un gris.
    let (x, y, ..) = place_dans_la_carte(
        &mb,
        glucose_core::geometry::Rect::new(13_000.0, 9_000.0, 10.0, 10.0),
        6.0,
        3.0,
    );
    let p = pixmap.pixel(x as u32, y as u32).expect("dans le pixmap");
    assert!(
        p.blue() as i32 - p.red() as i32 > 25,
        "la membrane doit garder sa couleur : {:?}",
        (p.red(), p.green(), p.blue())
    );
}

/// **Fiche 299 (décision du chef du 10/12) : la carte suit la place réduite** — un texte d'une minimisée
/// y laisse sa marque là où l'œil le voit, dans la boîte de sa membrane, pas à sa place vraie.
#[test]
fn minimap_2_un_noeud_reduit_laisse_sa_marque_dans_sa_minimisee() {
    use glucose_core::types::MembraneMode;
    let mut store = Store::new("test");
    let board = store.project.boards.first_mut().expect("tableau");
    let mut m = Annotation::membrane("m", 100.0, 100.0, 400.0, 400.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    board.annotations.push(m);
    let mut t = Annotation::text("t", 3_000.0, 3_000.0, "loin");
    t.set_membrane_id(Some("m".into()));
    board.annotations.push(t);
    let theme = Theme::dark();
    let (pixmap, mb) = dessinee(&store, &theme);
    let board = store.active_board().expect("tableau");
    let vraie = board
        .annotations
        .iter()
        .find(|a| a.id() == "t")
        .and_then(Annotation::rect)
        .expect("boîte");
    let carte = glucose_core::membrane_reduite::carte_des_reductions(board, None);
    let vue = crate::renderer::reduites::boite_dessinee(carte.as_ref(), "t", vraie);
    assert!(vue.right() < 600.0, "dessiné dans sa minimisée : {vue:?}");
    let (x, y, w, h) = place_dans_la_carte(&mb, vue, 6.0, 3.0);
    let p = pixmap
        .pixel((x + w / 2.0) as u32, (y + h / 2.0) as u32)
        .expect("dans le pixmap");
    assert!(
        [p.red(), p.green(), p.blue()]
            .iter()
            .all(|c| c.abs_diff(0xe6) <= 2),
        "sa marque claire là où il se voit : {:?}",
        (p.red(), p.green(), p.blue())
    );
}
