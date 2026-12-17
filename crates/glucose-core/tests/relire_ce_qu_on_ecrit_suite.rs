//! **Tout ce que Glucose écrit, il le relit.** Le lecteur d'octets refuse un nombre que Glucose ne
//! porte pas (`NOMBRE_PORTE`) ; l'écriture l'y ramène. Un déplacement, lui, s'arrête au bord du
//! monde (fiche 409).

use glucose_core::monde::MONDE;
use glucose_core::persist;
use glucose_core::persist::bytes::NOMBRE_PORTE;
use glucose_core::store::Store;
use glucose_core::types::{AssetStore, BoardImage};

#[test]
fn test_un_document_pousse_au_bout_du_monde_se_rouvre() {
    let mut store = Store::new("bout du monde");
    let board = store.project.active_board_id.clone();
    store.add_image(&board, BoardImage::new("img-1", 0.0, 0.0, 10.0, 10.0));
    store.select_image("img-1".into(), false);
    // Deux gestes dont la somme sortirait du monde : le second s'arrête au bord.
    store.move_selected(&board, MONDE, 0.0);
    store.move_selected(&board, MONDE, 0.0);

    let file = persist::encode(&store.project, &AssetStore::new(), 0);
    let relu = persist::decode(&file).expect("le document que Glucose vient d'écrire se rouvre");
    let image = &relu.project.boards[0].images[0];
    assert_eq!(
        image.rect().right(),
        MONDE,
        "l'image entière reste dans le monde"
    );
}

#[test]
fn test_un_nombre_qui_n_en_est_pas_un_ne_condamne_pas_le_document() {
    let mut store = Store::new("pas un nombre");
    let board = store.project.active_board_id.clone();
    store.add_image(
        &board,
        BoardImage::new("img-1", f64::NAN, f64::NEG_INFINITY, 10.0, 10.0),
    );

    let file = persist::encode(&store.project, &AssetStore::new(), 0);
    let relu = persist::decode(&file).expect("le document que Glucose vient d'écrire se rouvre");
    let image = &relu.project.boards[0].images[0];
    assert_eq!((image.x, image.y), (0.0, -NOMBRE_PORTE));
}
