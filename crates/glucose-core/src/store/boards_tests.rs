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

/// **🐞 465 — défaire la suppression d'un onglet n'emmène pas ailleurs que là où l'on regarde** : B supprimé depuis B
/// mène sur A ; parti voir C, `Ctrl+Z` rend B et `Ctrl+Y` le retire sans quitter C. Resté sur A, `Ctrl+Z` y ramène.
#[test]
fn bug_465_defaire_ne_quitte_pas_l_onglet_regarde() {
    let mut s = Store::new("onglets");
    let a = s.project.active_board_id.clone();
    let (b, c) = (s.add_board("B"), s.add_board("C"));
    let la = |s: &Store, id: &str| s.project.boards.iter().any(|x| x.id == id);
    s.set_active_board_id(&b);
    s.try_remove_board(&b).expect("B part");
    assert_eq!(s.active_board_id(), a, "sur l'onglet d'avant");
    s.set_active_board_id(&c);
    assert!(s.undo() && la(&s, &b), "B revient");
    assert_eq!(s.active_board_id(), c, "le regard reste sur C");
    assert!(s.redo() && !la(&s, &b), "B repart");
    assert_eq!(s.active_board_id(), c, "et le regard y reste");

    s.set_active_board_id(&a);
    assert!(s.undo() && la(&s, &b), "B revient");
    assert_eq!(s.active_board_id(), b, "personne n'a bougé : on y revient");
    assert!(s.redo() && !la(&s, &b), "B repart");
    assert_eq!(s.active_board_id(), a, "et l'on retourne sur A");
}
