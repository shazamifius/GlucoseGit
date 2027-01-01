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
