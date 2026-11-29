//! **Les pixels nets** (fiche 214 ; le « nearest neighbor » de PureRef) : de près, chaque pixel
//! de l'original devient un carré net ; de loin, l'image reste lissée. Un seul geste, d'un seul
//! sens pour toutes les images choisies, qui se défait.

use glucose_core::store::Store;
use glucose_core::types::{Affichage, BoardImage};

/// **Grossie, et seulement grossie** : une photo de 32 pixels sur 32 unités se montre en pixels
/// nets dès qu'un de ses pixels couvre plus d'un pixel de l'écran — l'échelle 1 est la limite,
/// exclue —, recadrage compris (une fenêtre de moitié montre ses pixels deux fois plus gros), et
/// jamais quand on ne l'a pas choisi.
#[test]
fn pixels_214_nets_seulement_grossie() {
    let mut img = BoardImage::new("i", 0.0, 0.0, 32.0, 32.0);
    (img.original_width, img.original_height) = (32.0, 32.0);
    assert!(
        !img.montree_en_pixels_nets(8.0),
        "lissée tant qu'on ne l'a pas choisi"
    );
    img.pixels_nets = true;
    assert!(img.montree_en_pixels_nets(8.0), "grossie huit fois");
    assert!(img.montree_en_pixels_nets(1.001), "à peine grossie");
    assert!(!img.montree_en_pixels_nets(1.0), "un pixel pour un pixel");
    assert!(
        !img.montree_en_pixels_nets(0.25),
        "réduite, elle reste lissée"
    );
    img.crop = glucose_core::types::Recadrage::depuis_les_marges(0.25, 0.25, 0.25, 0.25);
    assert!(
        img.montree_en_pixels_nets(0.6),
        "sa fenêtre de 16 pixels sur 32 unités : 0,5 pixel par unité, 0,6 la grossit déjà"
    );
    assert!(!img.montree_en_pixels_nets(0.4), "0,4 la réduit encore");
}

/// **D'un seul sens pour toutes** : un mélange passe en pixels nets, puis toutes reviennent
/// lissées ; le verrou en garde une ; un seul Ctrl+Z défait le geste.
#[test]
fn pixels_214_basculer_d_un_seul_sens_et_annuler() {
    let mut store = Store::new("pixels");
    let board = store.project.active_board_id.clone();
    let mut nette = BoardImage::new("n", 0.0, 0.0, 10.0, 10.0);
    nette.pixels_nets = true;
    store.add_image(&board, nette);
    store.add_image(&board, BoardImage::new("l", 50.0, 0.0, 10.0, 10.0));
    let mut fermee = BoardImage::new("v", 100.0, 0.0, 10.0, 10.0);
    fermee.locked = true;
    store.add_image(&board, fermee);
    store.journal.clear();
    let ids: Vec<String> = ["n", "l", "v"].map(String::from).to_vec();
    let nettes = |s: &Store| {
        ids.iter()
            .map(|i| s.image(&board, i).expect("là").pixels_nets)
            .collect::<Vec<_>>()
    };

    store.begin_live_edit();
    store.basculer_l_affichage(&board, &ids, Affichage::PixelsNets);
    store.end_live_edit();
    assert_eq!(
        nettes(&store),
        [true, true, false],
        "toutes nettes, sauf la verrouillée"
    );

    store.begin_live_edit();
    store.basculer_l_affichage(&board, &ids, Affichage::PixelsNets);
    store.end_live_edit();
    assert_eq!(nettes(&store), [false, false, false], "puis toutes lissées");

    store.undo();
    assert_eq!(nettes(&store), [true, true, false], "un seul Ctrl+Z");
}

/// **Les niveaux de gris, le même geste** (fiche 215) : d'un seul sens, le verrou garde, un
/// Ctrl+Z ; les pixels nets n'en bougent pas.
#[test]
fn gris_215_basculer_d_un_seul_sens_sans_toucher_aux_pixels() {
    let mut store = Store::new("gris");
    let board = store.project.active_board_id.clone();
    let mut nette = BoardImage::new("n", 0.0, 0.0, 10.0, 10.0);
    nette.pixels_nets = true;
    store.add_image(&board, nette);
    let mut fermee = BoardImage::new("v", 50.0, 0.0, 10.0, 10.0);
    fermee.locked = true;
    store.add_image(&board, fermee);
    store.journal.clear();
    let ids: Vec<String> = ["n", "v"].map(String::from).to_vec();
    let grises = |s: &Store| {
        ids.iter()
            .map(|i| s.image(&board, i).expect("là").gris)
            .collect::<Vec<_>>()
    };
    store.begin_live_edit();
    store.basculer_l_affichage(&board, &ids, Affichage::Gris);
    store.end_live_edit();
    assert_eq!(grises(&store), [true, false], "grise, sauf la verrouillée");
    assert!(
        store.image(&board, "n").expect("n").pixels_nets,
        "ses pixels nets restent"
    );
    store.undo();
    assert_eq!(grises(&store), [false, false], "un seul Ctrl+Z");
}
