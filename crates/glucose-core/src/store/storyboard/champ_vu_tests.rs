use crate::store::storyboard::Grille;
use crate::store::Store;

fn un_storyboard(champs: &[&str]) -> (Store, String, String) {
    let mut s = Store::new("champs");
    let b = s.project.active_board_id.clone();
    s.poser_le_storyboard(&b, Grille::default(), (0.0, 0.0));
    let sb = s.storyboards(&b)[0].id.clone();
    while s.storyboard(&b, &sb).is_some_and(|t| !t.champs.is_empty()) {
        s.retirer_le_champ((&b, &sb), 0);
    }
    for nom in champs {
        s.ajouter_un_champ((&b, &sb), nom);
    }
    (s, b, sb)
}

/// **🐞 508 : un champ se retrouve par son nom**, où qu'il soit passé ; renommé, retiré, ou devenu l'un de deux homonymes, il ne se
/// retrouve pas : mieux vaut rien que le voisin.
#[test]
fn bug_508_un_champ_se_retrouve_par_son_nom() {
    let (mut s, b, sb) = un_storyboard(&["A", "B", "C"]);
    let ou = (b.as_str(), sb.as_str());
    let vu = s.voir_le_champ(ou, 1).expect("B");
    assert_eq!(s.voir_le_champ(ou, 3), None);
    assert_eq!(s.retrouver_le_champ(ou, &vu), Some(1));
    s.retirer_le_champ(ou, 0);
    assert_eq!(s.retrouver_le_champ(ou, &vu), Some(0), "B a pris sa place");
    s.ajouter_un_champ(ou, "B");
    assert_eq!(s.retrouver_le_champ(ou, &vu), None, "lequel ?");
    s.retirer_le_champ(ou, 2);
    s.nommer_le_champ(ou, 0, "Bruit");
    assert_eq!(s.retrouver_le_champ(ou, &vu), None, "renommé");

    let (mut s, b, sb) = un_storyboard(&["B", "B"]);
    let ou = (b.as_str(), sb.as_str());
    let vu = s.voir_le_champ(ou, 1).expect("le second");
    assert_eq!(s.retrouver_le_champ(ou, &vu), Some(1), "rien n'a bougé");
    s.retirer_le_champ(ou, 0);
    assert_eq!(s.retrouver_le_champ(ou, &vu), None, "lequel est parti ?");
}
