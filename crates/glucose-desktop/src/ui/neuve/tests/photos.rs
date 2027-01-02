//! Les gestes d'une photo choisie, dans la rangée du téléphone (fiche 741).

use super::*;
use crate::interactions::geste_de_photo::{Arme, GesteDePhoto};

/// **Une photo seule se recadre, une photo fermée se déverrouille au même endroit** (fiche 741) ; armé, « Recadrer » s'allume et
/// dit « Fini », là où le doigt est encore.
#[test]
fn neuve_741_recadrer_est_au_milieu() {
    let places = |choisis: &[&str], ferme: bool, arme: bool| {
        let (mut ui, mut store, typo, ecran) = allumee((360.0, 780.0), 1.0);
        avec_un_choix(&mut store, choisis);
        if ferme {
            let tableau = store.project.active_board_id.clone();
            store.toggle_lock_selection(&tableau);
        }
        if arme {
            ui.geste_de_photo = Some(Arme {
                geste: GesteDePhoto::Recadrer,
                photos: store.selected_image_ids.to_vec(),
            });
        }
        decider(&mut ui, &typo, &store, ecran);
        let r = placer(&store, &ui, &typo, ecran).expect("la rangée");
        let six = &r.cases[r.cases.len() - 6..];
        let milieu = six[1..4].iter();
        milieu.map(|c| (c.mot, c.active)).collect::<Vec<_>>()
    };
    // Fermée, elle refuse de tourner, et de se recadrer : pâles, à leur place (fiche 744).
    let pales = |choisis: &[&str], ferme: bool, points: (f32, f32)| {
        let (mut ui, mut store, typo, ecran) = allumee(points, 1.0);
        avec_un_choix(&mut store, choisis);
        if ferme {
            let tableau = store.project.active_board_id.clone();
            store.toggle_lock_selection(&tableau);
        }
        decider(&mut ui, &typo, &store, ecran);
        let r = placer(&store, &ui, &typo, ecran).expect("la rangée");
        let du_choix = |c: &&super::super::rangee::Case| matches!(c.geste, Geste::Choix(_));
        let pales = r.cases.iter().filter(du_choix).filter(|c| c.eteinte);
        pales.map(|c| c.mot).collect::<Vec<_>>()
    };
    let (telephone, pc) = ((360.0, 780.0), (1_920.0, 1_080.0));
    assert_eq!(pales(&["i"], true, telephone), ["Tourner"]);
    assert_eq!(pales(&["i", "j"], true, telephone), ["Recadrer", "Tourner"]);
    assert_eq!(pales(&["i"], true, pc), ["Tourner", "Recadrer"]);
    for choisis in [&["i"][..], &["i", "j"], &["t"]] {
        for points in [telephone, pc] {
            assert!(pales(choisis, false, points).is_empty(), "{choisis:?}");
        }
    }
    let eteints = |mots: [&'static str; 3]| mots.map(|m| (m, false)).to_vec();
    let une = ["Répondre", "Recadrer", "Tourner"];
    assert_eq!(places(&["i"], false, false), eteints(une));
    let fermee = ["Répondre", "Déverrouiller", "Tourner"];
    assert_eq!(places(&["i"], true, false), eteints(fermee));
    let deux_fermees = ["Déverrouiller", "Recadrer", "Tourner"];
    assert_eq!(places(&["i", "j"], true, false), eteints(deux_fermees));
    for (choisis, avant) in [(&["i"][..], "Répondre"), (&["i", "j"][..], "Verrouiller")] {
        let attendu = [(avant, false), ("Fini", true), ("Tourner", false)];
        assert_eq!(places(choisis, false, true), attendu);
    }
}
