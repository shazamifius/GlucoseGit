//! **Un mot s'allume sans que le document change** (ALLUME-1, fiche 714) : les tuiles déjà prêtes le montrent,
//! et reviennent telles qu'elles étaient quand il s'éteint.

use super::*;
use crate::renderer::Renderer;
use glucose_core::quadtree::{tous_les_rangs, SpatialHash};

#[test]
fn allume_714_les_tuiles_deja_pretes_suivent_le_mot() {
    let mut store = Store::new("mot");
    let b = store.project.active_board_id.clone();
    store.add_annotation(&b, Annotation::text("oui", 100.0, 100.0, "ranger"));
    store.add_annotation(&b, Annotation::text("non", 500.0, 100.0, "la mer"));
    let document = store.clone();
    let board = document.active_board().expect("un tableau");
    let mut index = SpatialHash::new(CELLULE);
    index.index_board(board);
    let rangs = tous_les_rangs(board);
    let vp = Viewport {
        scale: 1.0,
        x: 0.0,
        y: 0.0,
    };
    let regard = crate::renderer::Regard::immobile();
    let regime = Regime::de((vp, 1.0), regard, (1200, 600), 0.0);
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
    // Les lueurs, dans l'ordre du tableau : leur couleur et leur opacité.
    let relever = |renderer: &Renderer, pavage: &mut Pavage, store: &Store| -> Vec<[f32; 4]> {
        pavage.avancer(
            (renderer.kit(), store, pass),
            (&[], &[], None, (&[], None)),
            (Duration::from_secs(60), ecran_du_monde(&regime)),
        );
        (pavage.a_poser(&regime).1.tuiles[0].elements.iter())
            .map(|l| [l.rouge, l.vert, l.bleu, l.alpha])
            .collect()
    };
    let (mut renderer, mut pavage) = (Renderer::new(), Pavage::default());
    let mut lueurs = |store: &Store| relever(&renderer, &mut pavage, store);
    let avant = lueurs(&store);
    assert_eq!(avant.len(), 2, "deux textes, deux lueurs");
    store.allumer(Some(["oui".to_string()].into()));
    let allume = lueurs(&store);
    assert!(
        allume[0][3] > avant[0][3],
        "il luit : {allume:?}, {avant:?}"
    );
    assert!(allume[0][0] > avant[0][0], "à l'encre du thème");
    assert!(allume[1][3] < avant[1][3], "l'autre pâlit");
    // Un autre mot, sur les mêmes textes : l'un s'éteint, l'autre s'allume.
    store.allumer(Some(["non".to_string()].into()));
    let autre = lueurs(&store);
    assert!(
        autre[0][3] < avant[0][3] && autre[1][3] > avant[1][3],
        "{autre:?}"
    );
    store.allumer(None);
    assert_eq!(lueurs(&store), avant, "éteint, tout revient");
    // Un texte nu n'a aucune lueur ; le mot l'allume quand même, et lui seul.
    renderer.theme.texte_nu = true;
    let mut pavage = Pavage::default();
    assert!(relever(&renderer, &mut pavage, &store).is_empty());
    store.allumer(Some(["oui".to_string()].into()));
    assert_eq!(relever(&renderer, &mut pavage, &store), [allume[0]]);
}
