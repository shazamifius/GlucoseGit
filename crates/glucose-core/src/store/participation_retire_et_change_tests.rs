//! **Un nœud retiré par l'un pendant que l'autre le change** (🐞 410, fiche 611) : au retour dans la salle. En direct : `mes_mots_tests.rs`.

use super::retour_tests::{ferme, revenir, revenir_de};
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

/// **Au retour comme en direct, seuls des mots font revenir** (🐞 411) : une note ou une photo déplacée, recolorée, agrandie
/// pendant qu'un autre la retirait part avec elle, chez les deux ; et cela se dit.
#[test]
fn retire_et_change_au_retour_411_un_noeud_seulement_deplace_part() {
    let (mut salle, alice, mut bob) = une_note();
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    alice.update_annotation(T, "n", |a| a.translate(30.0, 0.0));
    alice.colorer(T, &["n".into()], Some("#ff0000"));
    alice.update_image(T, "a", |i| i.width = 55.0);
    bob.remove_annotations(T, &["n"]);
    bob.remove_images(T, &["a"]);
    salle.poster(&mut bob);
    let revenu = revenir(&salle, &mut alice, vu, "a8");
    assert_eq!(revenu.conflits.len(), 2, "l'écran le dit : {revenu:?}");
    assert!(revenu.a_cote.is_empty(), "{:?}", revenu.a_cote);
    alice.partager_les_gestes();
    let partent = alice.prendre_les_sortants();
    assert!(partent.is_empty(), "rien ne revient chez les autres");
    salle.livrer(&mut bob);
    assert_eq!(textes(&alice), textes(&bob));
    let photos = |s: &Store| s.project.boards[0].images.clone();
    assert_eq!(photos(&alice), photos(&bob));
}

/// Un autre l'a rangée dans un dossier pendant que je la déplaçais : elle y est, sans copie dehors.
#[test]
fn retire_et_change_au_retour_411_range_par_un_autre_sans_copie() {
    let (mut salle, alice, mut bob) = une_note();
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    alice.update_annotation(T, "n", |a| a.translate(30.0, 0.0));
    let ailleurs = bob.add_board("ailleurs");
    let note = bob.project.boards[0].annotation("n").unwrap().clone();
    bob.remove_annotations(T, &["n"]);
    bob.add_annotation(&ailleurs, note);
    salle.poster(&mut bob);
    let revenu = revenir(&salle, &mut alice, vu, "a8");
    assert!(revenu.a_cote.is_empty(), "{:?}", revenu.a_cote);
    assert!(textes(&alice).is_empty(), "plus dehors");
    let range = alice.project.boards.iter().find(|b| b.id == ailleurs);
    assert!(range.unwrap().annotation("n").is_some(), "dedans");
}

/// **Sans passé commun, rien n'a été retiré** : la photo que la salle a autrement garde la mienne à côté.
#[test]
fn retire_et_change_au_retour_411_sans_passe_ma_photo_reste_a_cote() {
    let (mut salle, alice, mut bob) = une_note();
    let mut alice = ferme(&alice);
    alice.update_image(T, "a", |i| i.width = 55.0);
    bob.update_image(T, "a", |i| i.width = 66.0);
    salle.poster(&mut bob);
    let revenu = revenir_de(&salle, &mut alice, None, "a8");
    assert_eq!(revenu.a_cote, ["a"]);
}
