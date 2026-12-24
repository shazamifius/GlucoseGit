//! **Les halos prennent la couleur de l'IA dès qu'elle arrive** : un document vient de s'ouvrir, ses tuiles
//! sont prêtes, grises ; l'avis tombe, sans aucun geste.

use super::*;
use crate::parente::{Avis, AvisDUnNoeud};
use crate::renderer::Renderer;
use glucose_core::quadtree::{tous_les_rangs, SpatialHash};

#[test]
fn test_halo_un_avis_arrive_sans_geste_colore_les_tuiles_deja_pretes() {
    let mut store = Store::new("avis");
    let b = store.project.active_board_id.clone();
    store.add_annotation(&b, Annotation::text("t", 100.0, 100.0, "un texte"));
    let board = store.active_board().expect("un tableau");
    let mut index = SpatialHash::new(CELLULE);
    index.index_board(board);
    let rangs = tous_les_rangs(board);
    let vp = Viewport {
        scale: 1.0,
        x: 0.0,
        y: 0.0,
    };
    let regard = crate::renderer::Regard::immobile();
    let regime = Regime::de((vp, 1.0), regard, (800, 600), 0.0);
    let pass = ViewPass {
        board: Some(board),
        vp,
        visibles: &rangs,
        vues: &[],
        index: &index,
        contournement: None,
        header_h: 0.0,
        densite: 1.0,
    };
    let mut renderer = Renderer::new();
    let mut pavage = Pavage::default();
    let mut couleur = |renderer: &Renderer| {
        pavage.avancer(
            (renderer.kit(), &store, pass),
            (&[], &[], None, (&[], None)),
            (Duration::from_secs(60), ecran_du_monde(&regime)),
        );
        let lueur = pavage.a_poser(&regime).1.tuiles[0].elements[0];
        [lueur.rouge, lueur.vert, lueur.bleu]
    };
    let [r, v, b] = couleur(&renderer);
    assert!(r == v && v == b, "avant l'avis, un gris : {r} {v} {b}");
    let avis = AvisDUnNoeud {
        famille: Some(0),
        teinte: Some(2.0),
        surete: 1.0,
        parent: None,
    };
    renderer
        .sens_des_textes
        .poser(&Avis::from([("t".to_string(), avis)]));
    let [r, v, b] = couleur(&renderer);
    assert!(r != v || v != b, "l'avis arrivé, une couleur : {r} {v} {b}");
}
