//! 🐞 464 : un geste partagé défait pendant qu'un de ses nœuds manque finit défait en entier.

use super::super::tests::{depart, Salle};
use crate::store::{Bord, Store};
use crate::types::Annotation;

const T: &str = "main";

fn note(id: &str, x: f64) -> Annotation {
    let mut a = Annotation::text(id, x, 0.0, id);
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(100.0), Some(40.0));
    }
    a
}

fn x_de(s: &Store, id: &str) -> Option<f64> {
    let notes = &s.project.boards[0].annotations;
    notes.iter().find(|a| a.id() == id).map(Annotation::x)
}

/// Celui-ci envoie ce qu'il vient de faire ; les deux le reçoivent.
fn envoyer(salle: &mut Salle, qui: &mut Store, autre: &mut Store) {
    salle.poster(qui);
    salle.livrer(qui);
    salle.livrer(autre);
}

/// Alice et Bob, et trois notes d'Alice ; x et y choisies, z si l'on aligne.
fn a_deux(choisies: &[&str]) -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    for (id, x) in [("x", 300.0), ("y", 200.0), ("z", 120.0)] {
        alice.add_annotation(T, note(id, x));
    }
    alice.clear_selection();
    for id in choisies {
        alice.select_annotation((*id).into(), true);
    }
    envoyer(&mut salle, &mut alice, &mut bob);
    (salle, alice, bob)
}

/// Bob retire x ; Alice défait (y seule) ; Bob rend x ; Alice refait, puis défait : `fait` puis `defait` sont les places de
/// x et de y.
fn defaire_sans_x(
    (mut salle, mut alice, mut bob): (Salle, Store, Store),
    fait: (f64, f64),
    defait: (f64, f64),
) {
    let places = |s: &Store| (x_de(s, "x"), x_de(s, "y"));
    let (fait, defait) = (
        (Some(fait.0), Some(fait.1)),
        (Some(defait.0), Some(defait.1)),
    );
    envoyer(&mut salle, &mut alice, &mut bob);
    assert_eq!(places(&bob), fait, "le geste est arrivé");
    bob.remove_annotations(T, &["x"]);
    envoyer(&mut salle, &mut bob, &mut alice);
    assert!(alice.undo());
    envoyer(&mut salle, &mut alice, &mut bob);
    assert_eq!(places(&alice), (None, defait.1), "y seule est là");
    assert!(bob.undo());
    envoyer(&mut salle, &mut bob, &mut alice);
    assert_eq!(
        places(&alice),
        (fait.0, defait.1),
        "x revient, telle que faite"
    );
    for tour in 0..2 {
        assert!(alice.redo());
        envoyer(&mut salle, &mut alice, &mut bob);
        assert_eq!(places(&alice), fait, "refait, tour {tour}");
        assert!(alice.undo());
        envoyer(&mut salle, &mut alice, &mut bob);
        assert_eq!(places(&alice), defait, "défait en entier, tour {tour}");
    }
    assert_eq!(alice.project.boards, bob.project.boards);
}

/// Un alignement : chaque note a son édition.
#[test]
fn bug_464_un_alignement_defait_sans_un_noeud_finit_defait_en_entier() {
    let (salle, mut alice, bob) = a_deux(&["x", "y", "z"]);
    assert_eq!(alice.aligner_la_selection(T, Bord::Gauche), 2);
    defaire_sans_x((salle, alice, bob), (120.0, 120.0), (300.0, 200.0));
}

/// Un déplacement : une seule édition pour les deux, dont une part manque. Refaire ne pousse pas x une deuxième fois.
#[test]
fn bug_464_un_deplacement_defait_sans_un_noeud_finit_defait_en_entier() {
    let (salle, mut alice, bob) = a_deux(&["x", "y"]);
    alice.move_selected(T, 40.0, 0.0);
    defaire_sans_x((salle, alice, bob), (340.0, 240.0), (300.0, 200.0));
}

/// Une pose de deux notes : défaire sans x retire y ; refaire ne ressuscite pas ce que Bob a retiré.
#[test]
fn bug_464_refaire_ne_ressuscite_pas_ce_qu_un_autre_a_retire() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.begin_live_edit();
    alice.add_annotation(T, note("x", 300.0));
    alice.add_annotation(T, note("y", 200.0));
    alice.end_live_edit();
    envoyer(&mut salle, &mut alice, &mut bob);
    bob.remove_annotations(T, &["x"]);
    envoyer(&mut salle, &mut bob, &mut alice);
    assert!(alice.undo());
    assert_eq!((x_de(&alice, "x"), x_de(&alice, "y")), (None, None));
    assert!(alice.redo());
    envoyer(&mut salle, &mut alice, &mut bob);
    assert_eq!((x_de(&alice, "x"), x_de(&alice, "y")), (None, Some(200.0)));
    assert!(bob.undo());
    envoyer(&mut salle, &mut bob, &mut alice);
    assert_eq!(x_de(&alice, "x"), Some(300.0), "Bob rend x");
    assert!(alice.undo());
    envoyer(&mut salle, &mut alice, &mut bob);
    assert_eq!(
        (x_de(&alice, "x"), x_de(&alice, "y")),
        (None, None),
        "la pose entière"
    );
    assert_eq!(alice.project.boards, bob.project.boards);
}
