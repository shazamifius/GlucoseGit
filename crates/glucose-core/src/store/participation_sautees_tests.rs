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

/// **Sautée deux fois sans refus, c'est une panne : rien ne se perd**.
/// Le geste reste ici, et l'état d'ici repart sous un nom neuf : il arrive chez Bob.
#[test]
fn bug_83_une_lettre_sautee_deux_fois_reste_ici_et_arrive_ailleurs() {
    let (salle, mut alice, mut bob) = trois_gestes_dont_un_saute();
    salle.livrer(&mut alice);
    assert_eq!(alice.prendre_les_sautees(), (1, 0));
    // La renvoyée ne l'atteint pas non plus ; le geste suivant, si.
    alice.partager_les_gestes();
    assert_eq!(alice.prendre_les_sortants().len(), 1, "la renvoyée part");
    let mut salle = salle;
    alice.update_image(T, "a", |i| i.x = 40.0);
    salle.poster(&mut alice);
    assert!(salle.livrer(&mut alice).is_empty(), "aucun « deux gestes »");
    assert_eq!(x_de(&alice, "b"), Some(20.0), "son geste reste ici");
    assert_eq!(alice.prendre_les_sautees(), (1, 0), "il repart");
    alice.partager_les_gestes();
    let neufs = alice.prendre_les_sortants();
    let noms: Vec<&str> = neufs.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(
        noms,
        ["a7-6"],
        "sous un nom neuf, pas celui de la sautée (a7-3)"
    );
    for s in neufs {
        let n = salle.lettres.len() as u64 + 1;
        salle.lettres.push((n, s));
    }
    salle.livrer(&mut alice);
    assert_eq!(attente(&alice), 0, "la file s'est vidée");
    salle.livrer(&mut bob);
    assert_eq!(x_de(&bob, "b"), Some(20.0), "il est arrivé chez Bob");
    assert_eq!(
        alice.project.boards, bob.project.boards,
        "les deux canevas sont les mêmes"
    );
}

/// **Un refus de la salle défait ici** : « ce code ne fait que lire » vaut pour toutes les lettres
/// qui attendent. Ce Glucose devient lecteur ; ses gestes en attente se défont et se comptent pour
/// le dire ; le canevas redevient celui de la salle.
#[test]
fn bug_83_un_refus_de_la_salle_defait_ici() {
    let (salle, mut alice, mut bob) = depart();
    alice.update_image(T, "b", |i| i.x = 20.0);
    alice.partager_les_gestes();
    assert_eq!(attente(&alice), 1);
    alice.la_salle_refuse_d_ecrire();
    assert_eq!(x_de(&alice, "b"), Some(1.0), "défait ici");
    assert_eq!(attente(&alice), 0, "plus rien n'attend");
    let p = alice.partage.as_ref().expect("partagé");
    assert_eq!(
        (p.ecrivain, p.defaits_au_lecteur),
        (false, 1),
        "lecteur, et ça se dit"
    );
    super::tests::de_la_salle(&mut alice);
    salle.livrer(&mut bob);
    assert_eq!(alice.project.boards, bob.project.boards, "comme la salle");
}

/// **La renvoyée passe après ce qui est déjà parti, chez tous** : la sautée et un geste plus
/// récent touchent la même photo. La salle aura la renvoyée en dernier ; le canevas d'ici rejoue
/// cet ordre-là, pour finir comme celui de Bob — la limite dite (fiche 337) : une fois, la valeur
/// plus ancienne revient, partout pareil.
#[test]
fn bug_83_la_renvoyee_passe_apres_chez_tous() {
    let (mut salle, mut alice, mut bob) = depart();
    for x in [10.0, 30.0] {
        alice.update_image(T, "b", |i| i.x = x);
        alice.partager_les_gestes();
    }
    let mut sortants = alice.prendre_les_sortants();
    sortants.remove(0);
    for s in sortants {
        let n = salle.lettres.len() as u64 + 1;
        salle.lettres.push((n, s));
    }
    salle.livrer(&mut alice);
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    assert_eq!(
        x_de(&bob, "b"),
        Some(10.0),
        "la salle a la renvoyée en dernier"
    );
    assert_eq!(
        alice.project.boards, bob.project.boards,
        "et le canevas d'ici aussi"
    );
}

/// Alice ouvre un onglet, puis écrit dedans ; la salle ne reçoit pas la lettre de l'onglet, seulement celle du texte.
fn un_onglet_saute_puis_un_texte() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, bob) = depart();
    let onglet = alice.add_board("Neuf");
    alice.partager_les_gestes();
    alice.add_image(
        &onglet,
        crate::types::BoardImage::new("ecrit", 5.0, 0.0, 10.0, 10.0),
    );
    alice.partager_les_gestes();
    let mut sortants = alice.prendre_les_sortants();
    assert_eq!(sortants.len(), 2);
    sortants.remove(0);
    for s in sortants {
        let n = salle.lettres.len() as u64 + 1;
        salle.lettres.push((n, s));
    }
    (salle, alice, bob, onglet)
}

/// Combien de photos porte cet onglet ; `None` s'il n'est pas là.
fn dans_l_onglet(s: &Store, onglet: &str) -> Option<usize> {
    let b = s.project.boards.iter().find(|b| b.id == onglet)?;
    Some(b.images.len())
}

/// **Un onglet dont la lettre s'est perdue repart avec ce qu'on y a posé depuis** : la salle numérote cette suite avant lui,
/// et elle n'y trouvait pas sa place.
#[test]
fn bug_311_un_onglet_saute_repart_avec_ce_qu_on_y_a_mis() {
    let (mut salle, mut alice, mut bob, onglet) = un_onglet_saute_puis_un_texte();
    salle.livrer(&mut alice);
    assert_eq!(
        dans_l_onglet(&alice, &onglet),
        Some(1),
        "rien ne se perd ici"
    );
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    assert_eq!(dans_l_onglet(&alice, &onglet), Some(1), "ni ensuite");
    assert_eq!(dans_l_onglet(&bob, &onglet), Some(1), "ni chez Bob");
    assert_eq!(alice.project.boards, bob.project.boards);
}

/// **Perdue une seconde fois, elle repart encore entière**, et ce qu'on y a mis entre-temps avec elle.
#[test]
fn bug_311_perdu_deux_fois_l_onglet_repart_entier() {
    let (mut salle, mut alice, mut bob, onglet) = un_onglet_saute_puis_un_texte();
    salle.livrer(&mut alice);
    alice.partager_les_gestes();
    assert_eq!(alice.prendre_les_sortants().len(), 1, "la renvoyée se perd");
    alice.add_image(
        &onglet,
        crate::types::BoardImage::new("encore", 50.0, 0.0, 10.0, 10.0),
    );
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    assert_eq!(
        dans_l_onglet(&alice, &onglet),
        Some(2),
        "rien ne se perd ici"
    );
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    assert_eq!(dans_l_onglet(&bob, &onglet), Some(2), "ni chez Bob");
    assert_eq!(alice.project.boards, bob.project.boards);
}

/// Ces lettres d'Alice, sauf les `perdues` premières, arrivent à la salle.
fn poster_sauf(salle: &mut Salle, alice: &mut Store, perdues: usize) {
    alice.partager_les_gestes();
    for s in alice.prendre_les_sortants().into_iter().skip(perdues) {
        let n = salle.lettres.len() as u64 + 1;
        salle.lettres.push((n, s));
    }
}

/// **L'onglet et ce qu'on y a mis se perdent tous les deux** : l'onglet repart déjà plein, la photo repart aussi ; elle n'y est
/// qu'une fois.
#[test]
fn bug_311_l_onglet_et_sa_photo_perdus_ne_la_doublent_pas() {
    let (mut salle, mut alice, mut bob) = depart();
    let onglet = alice.add_board("Neuf");
    alice.partager_les_gestes();
    alice.add_image(
        &onglet,
        crate::types::BoardImage::new("ecrit", 5.0, 0.0, 10.0, 10.0),
    );
    alice.partager_les_gestes();
    alice.update_image(T, "a", |i| i.x = 40.0);
    poster_sauf(&mut salle, &mut alice, 2);
    salle.livrer(&mut alice);
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    assert_eq!(dans_l_onglet(&alice, &onglet), Some(1), "ici");
    assert_eq!(dans_l_onglet(&bob, &onglet), Some(1), "chez Bob");
    assert_eq!(alice.project.boards, bob.project.boards);
}

/// **Un onglet perdu, retiré depuis, ne revient pas.**
#[test]
fn bug_311_un_onglet_retire_depuis_ne_revient_pas() {
    let (mut salle, mut alice, mut bob) = depart();
    let onglet = alice.add_board("Neuf");
    alice.partager_les_gestes();
    alice.try_remove_board(&onglet).expect("il en reste un");
    poster_sauf(&mut salle, &mut alice, 1);
    salle.livrer(&mut alice);
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    assert_eq!(dans_l_onglet(&alice, &onglet), None, "ici");
    assert_eq!(dans_l_onglet(&bob, &onglet), None, "chez Bob");
    assert_eq!(alice.project.boards, bob.project.boards);
}
