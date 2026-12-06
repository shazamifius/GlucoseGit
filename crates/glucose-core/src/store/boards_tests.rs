//! Les gardes des tableaux (singe du 06/12).

use super::*;
use crate::types::CanvasFolder;

/// **Un tableau ouvert par un dossier porte le nom de l'onglet qui le contient**, un onglet le
/// sien, un tableau inconnu aucun.
#[test]
fn le_nom_de_l_onglet_est_celui_de_la_racine() {
    let mut s = Store::new("onglets");
    s.create_folder("main", CanvasFolder::new("dos", "d", ""));
    let ouvre = s.project.boards[0].folders[0].child_board_id.clone();
    let nom = s.project.boards[0].name.clone();
    assert_eq!(s.nom_de_l_onglet("main"), Some(nom.as_str()));
    assert_eq!(s.nom_de_l_onglet(&ouvre), Some(nom.as_str()));
    assert_eq!(s.nom_de_l_onglet("inconnu"), None);
}

/// L'enveloppe silencieuse retire le tableau et le dit ; elle dit non quand c'est le dernier.
#[test]
#[allow(deprecated)]
fn remove_board_dit_si_le_tableau_est_parti() {
    let mut s = Store::new("deux");
    let b2 = s.add_board("deux");
    assert!(s.remove_board(&b2));
    assert!(!s.project.boards.iter().any(|b| b.id == b2));
    assert!(!s.remove_board("main"), "le dernier reste");
    assert_eq!(s.project.boards.len(), 1);
}
