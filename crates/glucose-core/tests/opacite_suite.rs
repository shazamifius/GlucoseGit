//! **L'opacité d'une image** (fiche 216 ; l'« opacité d'une image » de PureRef) : une matière de
//! l'image, sur 255, jamais sous l'estompe ; elle se multiplie à ce que les lentilles laissent.
//! Le glisser la pousse pour chaque image choisie, leurs écarts gardés ; « Rendre opaque » la remet.

use glucose_core::store::Store;
use glucose_core::timeline::ESTOMPE;
use glucose_core::types::{BoardImage, Remise};

/// **La loi** : sur 255 au plus proche, jamais sous l'estompe ; la présence est le produit de
/// l'opacité et de ce que les lentilles laissent, jamais sous l'estompe non plus.
#[test]
fn opacite_216_la_loi() {
    assert_eq!(BoardImage::OPACITE_MINIMALE, 31, "0,12 × 255 = 30,6");
    assert_eq!(BoardImage::opacite_permise(1.0), 255);
    assert_eq!(
        BoardImage::opacite_permise(1.7),
        255,
        "jamais plus qu'opaque"
    );
    assert_eq!(
        BoardImage::opacite_permise(0.5),
        128,
        "127,5 au plus proche"
    );
    assert_eq!(BoardImage::opacite_permise(0.0), 31, "jamais caché");
    assert_eq!(BoardImage::opacite_permise(-3.0), 31);
    let mut img = BoardImage::new("i", 0.0, 0.0, 10.0, 10.0);
    assert_eq!(img.opacite, 255, "opaque à la naissance");
    assert_eq!(img.presence_sous(1.0), 1.0);
    assert_eq!(img.presence_sous(ESTOMPE), ESTOMPE, "l'estompe seule");
    img.opacite = 51;
    assert!(
        (img.presence_sous(1.0) - 0.2).abs() < 1e-6,
        "sans lentille, son opacité"
    );
    assert_eq!(
        img.presence_sous(0.5),
        ESTOMPE,
        "0,1 : remontée à l'estompe"
    );
    img.opacite = 128;
    assert!(
        (img.presence_sous(0.5) - 128.0 / 510.0).abs() < 1e-6,
        "le produit"
    );
}

/// **Le glisser** : chaque image poussée du même écart depuis la sienne, leurs écarts gardés,
/// bornées des deux côtés ; le verrou en garde une ; le geste entier se défait d'un Ctrl+Z ;
/// « Rendre opaque » la remet, et ne s'offre qu'à une image transparente.
#[test]
fn opacite_216_pousser_garde_les_ecarts_et_se_defait() {
    let mut store = Store::new("opacité");
    let board = store.project.active_board_id.clone();
    let mut moitie = BoardImage::new("m", 0.0, 0.0, 10.0, 10.0);
    moitie.opacite = 128;
    store.add_image(&board, moitie);
    store.add_image(&board, BoardImage::new("o", 50.0, 0.0, 10.0, 10.0));
    let mut fermee = BoardImage::new("f", 100.0, 0.0, 10.0, 10.0);
    fermee.locked = true;
    store.add_image(&board, fermee);
    let opacites =
        |s: &Store| ["m", "o", "f"].map(|id| s.image(&board, id).expect("l'image").opacite);
    let departs: Vec<(String, u8)> = ["m", "o", "f"]
        .iter()
        .map(|id| {
            (
                id.to_string(),
                store.image(&board, id).expect("l'image").opacite,
            )
        })
        .collect();

    store.begin_live_edit();
    store.pousser_l_opacite(&board, &departs, -0.2);
    assert_eq!(
        opacites(&store),
        [77, 204, 255],
        "−0,2 chacune ; la verrouillée ne bouge pas"
    );
    store.pousser_l_opacite(&board, &departs, -0.9);
    assert_eq!(opacites(&store), [31, 31, 255], "jamais sous l'estompe");
    store.pousser_l_opacite(&board, &departs, 0.6);
    assert_eq!(opacites(&store), [255, 255, 255], "jamais plus qu'opaque");
    store.pousser_l_opacite(&board, &departs, -0.5);
    store.end_live_edit();
    assert_eq!(opacites(&store), [31, 128, 255]);
    store.undo();
    assert_eq!(
        opacites(&store),
        [128, 255, 255],
        "un seul Ctrl+Z défait tout le glisser"
    );

    let ids = ["m".to_string(), "o".to_string()];
    let image = |s: &Store, id: &str| s.image(&board, id).expect("l'image").clone();
    assert!(!image(&store, "m").est_remise(Remise::Opacite));
    assert!(
        image(&store, "o").est_remise(Remise::Opacite),
        "opaque : rien à remettre"
    );
    store.remettre_les_images(&board, &ids, Remise::Opacite);
    assert_eq!(opacites(&store), [255, 255, 255], "rendue opaque");
}
