//! **Tout ce que Glucose écrit, il le relit.** Le lecteur d'octets refuse un nombre hors de la
//! borne du monde ; deux gestes permis, ou une somme, peuvent pourtant y mener en mémoire. Ce
//! qui part sur le disque (ou vers un autre appareil) y est donc ramené par l'écriture.

use glucose_core::geometry::BORNE_DU_MONDE;
use glucose_core::persist;
use glucose_core::store::Store;
use glucose_core::types::{AssetStore, BoardImage};

#[test]
fn test_un_document_pousse_au_bout_du_monde_se_rouvre() {
    let mut store = Store::new("bout du monde");
    let board = store.project.active_board_id.clone();
    store.add_image(&board, BoardImage::new("img-1", 0.0, 0.0, 10.0, 10.0));
    store.select_image("img-1".into(), false);
    // Deux gestes dont chacun est permis : leur somme sort du monde.
    store.move_selected(&board, BORNE_DU_MONDE, 0.0);
    store.move_selected(&board, BORNE_DU_MONDE, 0.0);

    let file = persist::encode(&store.project, &AssetStore::new(), 0);
    let relu = persist::decode(&file).expect("le document que Glucose vient d'écrire se rouvre");
    let x = relu.project.boards[0].images[0].x;
    assert_eq!(x, BORNE_DU_MONDE);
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
    assert_eq!((image.x, image.y), (0.0, -BORNE_DU_MONDE));
}
