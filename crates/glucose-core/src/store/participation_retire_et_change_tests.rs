//! **Un nœud retiré par l'un pendant que l'autre le change** (🐞 410, fiche 611) : au retour dans la salle. En direct : `mes_mots_tests.rs`.

use super::retour_tests::{ferme, revenir};
use super::tests::{depart, Salle};
use super::*;
use crate::types::Annotation;

const T: &str = "main";

/// Alice et Bob voient la note « n ».
fn une_note() -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_annotation(T, Annotation::text("n", 0.0, 500.0, "avant"));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    (salle, alice, bob)
}

fn change(s: &mut Store) {
    s.ecrire_le_texte(T, "n", "mes mots");
}

fn textes(s: &Store) -> Vec<String> {
    let notes = s.project.boards[0].annotations.iter();
    notes.filter_map(Annotation::own_text).collect()
}

/// **Au retour, mes mots restent** : changés pendant qu'un autre retirait la note, ils se reposent à côté, et cela se dit.
#[test]
fn retire_et_change_au_retour_les_mots_restent() {
    let (mut salle, alice, mut bob) = une_note();
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    change(&mut alice);
    bob.remove_annotations(T, &["n"]);
    salle.poster(&mut bob);
    let revenu = revenir(&salle, &mut alice, vu, "a8");
    assert_eq!(textes(&alice), ["mes mots"]);
    assert_eq!(revenu.a_cote, ["n"]);
}
