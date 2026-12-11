//! 🐞 83 (fiche 337) : **une lettre que la salle saute ne verrouille plus la file**. La salle
//! simulée ne reçoit pas une lettre du milieu : les retours qui suivent se reconnaissent par leur
//! nom, la sautée repart une fois, et arrive chez l'autre ; sautée encore, elle est perdue et se dit.

use super::tests::{depart, Salle};
use super::*;

const T: &str = "main";

fn x_de(s: &Store, id: &str) -> Option<f64> {
    let b = &s.project.boards[0];
    b.images.iter().find(|i| i.id == id).map(|i| i.x)
}

fn attente(s: &Store) -> usize {
    s.partage.as_ref().map_or(0, Participation::en_attente)
}

/// Alice fait trois gestes sur trois photos ; la salle ne reçoit pas celui du milieu.
fn trois_gestes_dont_un_saute() -> (Salle, Store, Store) {
    let (mut salle, mut alice, bob) = depart();
    for (id, x) in [("a", 10.0), ("b", 20.0), ("c", 30.0)] {
        alice.update_image(T, id, |i| i.x = x);
        alice.partager_les_gestes();
    }
    let mut sortants = alice.prendre_les_sortants();
    assert_eq!(sortants.len(), 3);
    sortants.remove(1);
    for s in sortants {
        let n = salle.lettres.len() as u64 + 1;
        salle.lettres.push((n, s));
    }
    (salle, alice, bob)
}

/// **Les retours suivants sont reconnus, la file se vide, aucun conflit ne se dit, et la lettre
/// sautée arrive ailleurs.** Avant, la sautée restait en tête jusqu'à la fermeture : chaque retour
/// se rejouait comme le geste d'un autre, avec ses « rencontres ».
#[test]
fn bug_83_une_lettre_sautee_repart_et_la_file_se_vide() {
    let (mut salle, mut alice, mut bob) = trois_gestes_dont_un_saute();
    assert!(salle.livrer(&mut alice).is_empty(), "aucun « deux gestes »");
    assert_eq!(alice.prendre_les_sautees(), (1, 0), "une lettre repart");
    assert_eq!(attente(&alice), 1, "seule la renvoyée attend");
    salle.poster(&mut alice);
    assert!(salle.livrer(&mut alice).is_empty());
    assert_eq!(attente(&alice), 0, "la file s'est vidée");
    salle.livrer(&mut bob);
    assert_eq!(
        x_de(&bob, "b"),
        Some(20.0),
        "la sautée est arrivée chez Bob"
    );
    assert_eq!(
        alice.project.boards, bob.project.boards,
        "les deux canevas sont les mêmes"
    );
    assert_eq!(alice.prendre_les_sautees(), (0, 0), "rien de plus à dire");
}

/// **Sautée deux fois, elle est perdue, et se dit** : la file se vide quand même, et le canevas
/// d'ici redevient celui de la salle — celui de Bob.
#[test]
fn bug_83_une_lettre_sautee_deux_fois_est_perdue_et_se_dit() {
    let (salle, mut alice, mut bob) = trois_gestes_dont_un_saute();
    salle.livrer(&mut alice);
    assert_eq!(alice.prendre_les_sautees(), (1, 0));
    // La renvoyée ne l'atteint pas non plus ; le geste suivant, si.
    alice.partager_les_gestes();
    assert_eq!(alice.prendre_les_sortants().len(), 1, "la renvoyée part");
    let mut salle = salle;
    alice.update_image(T, "a", |i| i.x = 40.0);
    salle.poster(&mut alice);
    assert!(salle.livrer(&mut alice).is_empty());
    assert_eq!(
        alice.prendre_les_sautees(),
        (0, 1),
        "elle est perdue, et se dit"
    );
    assert_eq!(attente(&alice), 0, "la file s'est vidée");
    salle.livrer(&mut bob);
    assert_eq!(alice.project.boards, bob.project.boards, "comme la salle");
}
