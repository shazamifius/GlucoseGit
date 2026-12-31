//! Ce que l'ordre d'empilement garantit — et ce qu'il refuse d'inscrire dans l'historique.

use super::*;
use crate::types::{Annotation, BoardImage};

/// Un board portant `n` images nommées `i0`, `i1`, … dans cet ordre.
fn store_with(n: usize) -> Store {
    let mut store = Store::new("ordre");
    let board = store.project.active_board_id.clone();
    for k in 0..n {
        store.add_image(
            &board,
            BoardImage::new(format!("i{k}"), 0.0, 0.0, 100.0, 100.0),
        );
    }
    store.journal.clear();
    store
}

/// L'ordre des images du board actif, de l'arrière vers l'avant.
fn ordre(store: &Store) -> Vec<String> {
    store
        .active_board()
        .map(|b| b.images.iter().map(|i| i.id.clone()).collect())
        .unwrap_or_default()
}

fn board_id(store: &Store) -> String {
    store.project.active_board_id.clone()
}

fn select(store: &mut Store, ids: &[&str]) {
    store.set_selected_image_ids(ids.iter().map(|s| s.to_string()).collect());
}

#[test]
fn test_front_puts_the_selection_ahead_of_everything_else() {
    let mut store = store_with(5);
    let b = board_id(&store);
    select(&mut store, &["i1"]);
    assert_eq!(store.move_selection_in_stack(&b, StackMove::Front), 1);
    assert_eq!(ordre(&store), ["i0", "i2", "i3", "i4", "i1"]);
}

#[test]
fn test_back_puts_the_selection_behind_everything_else() {
    let mut store = store_with(5);
    let b = board_id(&store);
    select(&mut store, &["i3"]);
    assert_eq!(store.move_selection_in_stack(&b, StackMove::Back), 1);
    assert_eq!(ordre(&store), ["i3", "i0", "i1", "i2", "i4"]);
}

/// ORDER-1 — plusieurs nœuds montent ensemble sans se mélanger entre eux.
#[test]
fn test_order_1_a_multiple_selection_keeps_its_internal_order() {
    let mut store = store_with(6);
    let b = board_id(&store);
    select(&mut store, &["i1", "i4", "i0"]);
    assert_eq!(store.move_selection_in_stack(&b, StackMove::Front), 3);
    assert_eq!(
        ordre(&store),
        ["i2", "i3", "i5", "i0", "i1", "i4"],
        "i0 était devant i1, qui était devant i4 : ils le restent"
    );

    let mut store = store_with(6);
    let b = board_id(&store);
    select(&mut store, &["i1", "i4", "i0"]);
    assert_eq!(store.move_selection_in_stack(&b, StackMove::Back), 3);
    assert_eq!(ordre(&store), ["i0", "i1", "i4", "i2", "i3", "i5"]);
}

#[test]
fn test_undo_restores_the_exact_previous_order() {
    for mv in [StackMove::Front, StackMove::Back] {
        let mut store = store_with(6);
        let b = board_id(&store);
        let avant = ordre(&store);
        select(&mut store, &["i1", "i4"]);
        store.move_selection_in_stack(&b, mv);
        assert_ne!(ordre(&store), avant, "{mv:?} n'a rien fait");

        assert!(store.undo(), "{mv:?} : rien à défaire");
        assert_eq!(ordre(&store), avant, "{mv:?} : l'ordre n'est pas revenu");

        assert!(store.redo(), "{mv:?} : rien à refaire");
        assert_ne!(
            ordre(&store),
            avant,
            "{mv:?} : le rétablissement n'a rien fait"
        );
    }
}

/// Un geste sans effet n'entre pas dans l'historique : sinon `Ctrl+Z` serait à faire deux
/// fois pour annuler la dernière chose qui a vraiment changé.
#[test]
fn test_a_selection_already_at_the_edge_records_nothing() {
    let mut store = store_with(4);
    let b = board_id(&store);

    select(&mut store, &["i3"]);
    assert_eq!(store.move_selection_in_stack(&b, StackMove::Front), 0);
    assert_eq!(store.undo_depth(), 0);

    select(&mut store, &["i0", "i1"]);
    assert_eq!(store.move_selection_in_stack(&b, StackMove::Back), 0);
    assert_eq!(store.undo_depth(), 0);

    // En revanche, deux nœuds au bord mais **séparés** ont bien quelque chose à faire :
    // se rassembler.
    select(&mut store, &["i0", "i2"]);
    assert_eq!(store.move_selection_in_stack(&b, StackMove::Back), 2);
    assert_eq!(ordre(&store), ["i0", "i2", "i1", "i3"]);
}

#[test]
fn test_nothing_selected_changes_nothing() {
    let mut store = store_with(3);
    let b = board_id(&store);
    store.clear_selection();
    assert_eq!(store.move_selection_in_stack(&b, StackMove::Front), 0);
    assert_eq!(ordre(&store), ["i0", "i1", "i2"]);
    assert_eq!(store.undo_depth(), 0);
}

/// Le geste est **un** geste : une seule entrée d'historique, quel que soit le nombre de
/// nœuds déplacés (fiche 09 § 2, R1).
#[test]
fn test_moving_many_nodes_is_one_single_undo_step() {
    let mut store = store_with(8);
    let b = board_id(&store);
    select(&mut store, &["i0", "i2", "i4", "i6"]);
    store.move_selection_in_stack(&b, StackMove::Front);
    assert_eq!(store.undo_depth(), 1, "quatre nœuds, un geste");
    store.undo();
    assert_eq!(
        ordre(&store),
        ["i0", "i1", "i2", "i3", "i4", "i5", "i6", "i7"]
    );
}

/// Images et annotations sont deux couches : chacune se réordonne chez elle, et le geste
/// reste unique.
#[test]
fn test_images_and_annotations_restack_in_their_own_layer() {
    let mut store = store_with(3);
    let b = board_id(&store);
    for k in 0..3 {
        store.add_annotation(&b, Annotation::text(format!("a{k}"), 0.0, 0.0, "x"));
    }
    store.journal.clear();

    store.set_selected_image_ids(vec!["i0".into()]);
    store.set_selected_annotation_ids(vec!["a0".into()]);
    assert_eq!(store.move_selection_in_stack(&b, StackMove::Front), 2);

    let board = store.active_board().expect("un board");
    assert_eq!(
        board
            .images
            .iter()
            .map(|i| i.id.as_str())
            .collect::<Vec<_>>(),
        ["i1", "i2", "i0"]
    );
    assert_eq!(
        board.annotations.iter().map(|a| a.id()).collect::<Vec<_>>(),
        ["a1", "a2", "a0"]
    );
    assert_eq!(store.undo_depth(), 1, "les deux couches, un seul geste");
}

/// **536 — « Au premier plan » ne s'offre que s'il se verrait** (fiche 706). Une photo sous un texte y restera quoi
/// qu'on fasse ; sous une autre photo, elle passe devant ; à côté, rien ne change.
#[test]
fn bug_536_l_ordre_ne_se_voit_qu_entre_noeuds_qui_se_croisent() {
    let mut store = Store::new("ordre");
    let b = board_id(&store);
    store.add_image(&b, BoardImage::new("sous", 0.0, 0.0, 100.0, 100.0));
    store.add_image(&b, BoardImage::new("loin", 900.0, 0.0, 100.0, 100.0));
    store.add_annotation(&b, Annotation::text("t", -20.0, -20.0, "par-dessus"));
    store.clear_selection();
    let verrait = |s: &Store| {
        [StackMove::Front, StackMove::Back].map(|mv| s.l_ordre_se_verrait(&board_id(s), mv))
    };
    assert_eq!(verrait(&store), [false, false], "rien de choisi");
    select(&mut store, &["sous"]);
    assert_eq!(verrait(&store), [false, false], "seul un texte la couvre");
    store.add_image(&b, BoardImage::new("dessus", 50.0, 0.0, 100.0, 100.0));
    select(&mut store, &["sous"]);
    store.set_selected_annotation_ids(Vec::new());
    assert_eq!(verrait(&store), [true, false], "une photo la couvre");
    store.move_selection_in_stack(&b, StackMove::Front);
    assert_eq!(verrait(&store), [false, true], "elle est passée devant");
    select(&mut store, &["sous", "dessus"]);
    assert_eq!(
        verrait(&store),
        [false, false],
        "tout ce qui se croise est choisi"
    );
}

/// Un texte et une membrane se croisent toujours, et l'ordre n'y change rien ; un post-it et une flèche sont de la même
/// couche.
#[test]
fn bug_536_chaque_sorte_a_sa_couche() {
    let mut store = Store::new("ordre");
    let b = board_id(&store);
    store.add_annotation(&b, Annotation::text("t", 10.0, 10.0, "dedans"));
    store.add_annotation(&b, Annotation::membrane("m", 0.0, 0.0, 500.0, 500.0));
    store.add_annotation(&b, Annotation::sticky("p", 20.0, 20.0, "un papier"));
    let choisir = |s: &mut Store, id: &str| {
        s.clear_selection();
        s.set_selected_annotation_ids(vec![id.into()]);
    };
    for id in ["t", "m", "p"] {
        choisir(&mut store, id);
        for mv in [StackMove::Front, StackMove::Back] {
            assert!(!store.l_ordre_se_verrait(&b, mv), "{id} {mv:?}");
        }
    }
    store.add_annotation(&b, Annotation::arrow("f", 0.0, 0.0, 50.0, 50.0));
    choisir(&mut store, "p");
    assert!(store.l_ordre_se_verrait(&b, StackMove::Front));
}
