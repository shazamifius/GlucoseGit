//! « Disposer en colonnes » sur un canevas partagé (fiche 488) : chez l'autre, tout ou rien ; chez un lecteur, rien.

use super::*;
use crate::types::Annotation;

/// Le canevas de la salle, et une membrane pleine, son voisin collé à elle.
fn rempli() -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_annotation(T, Annotation::membrane("m", 500.0, 0.0, 400.0, 3000.0));
    for i in 0..6 {
        let mut t = Annotation::text(format!("t{i}"), 540.0, 80.0 + 400.0 * f64::from(i), "Un.");
        t.set_membrane_id(Some("m".to_string()));
        alice.add_annotation(T, t);
    }
    alice.add_annotation(T, Annotation::text("voisin", 920.0, 0.0, "À côté."));
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!(alice.project.boards, bob.project.boards);
    (salle, alice, bob)
}

fn ranger(s: &mut Store) {
    s.begin_live_edit();
    s.disposer_en_colonnes(T, "m", 1.6);
    s.disposer_le_tableau(T, 1.6);
    s.end_live_edit();
}

/// **Une seule lettre part** : l'autre voit le tableau rangé en entier, jamais une moitié. Ce qu'il a bougé pendant ce temps
/// ne les sépare pas, et le `Ctrl+Z` de l'une les laisse d'accord.
#[test]
fn colonnes_9_l_autre_recoit_le_rangement_entier() {
    let (mut salle, mut alice, mut bob) = rempli();
    let (avant, lettres) = (alice.project.boards.clone(), salle.lettres.len());
    ranger(&mut alice);
    assert_ne!(alice.project.boards, avant);
    salle.poster(&mut alice);
    assert_eq!(salle.lettres.len(), lettres + 1, "un geste, une lettre");
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!(alice.project.boards, bob.project.boards);

    assert!(alice.undo());
    bob.update_image(T, "a", |i| i.x += 7000.0);
    salle.poster(&mut bob);
    salle.poster(&mut alice);
    tous(&salle, [&mut alice, &mut bob]);
    assert_eq!(
        alice.project.boards, bob.project.boards,
        "toujours d'accord"
    );
}

/// **Chez un lecteur, rien ne bouge**, pas même pendant le geste.
#[test]
fn colonnes_9_un_lecteur_ne_range_rien() {
    let (salle, _alice, _bob) = rempli();
    let mut carol = salle.rejoindre("c9", false);
    let avant = carol.project.boards.clone();
    carol.begin_live_edit();
    carol.disposer_le_tableau(T, 1.6);
    assert_eq!(carol.project.boards, avant, "au milieu du geste");
    carol.disposer_en_colonnes(T, "m", 1.6);
    carol.end_live_edit();
    assert_eq!(carol.project.boards, avant);
    assert!(!carol.can_undo());
}
