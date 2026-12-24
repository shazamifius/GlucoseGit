//! **Les trous que la seconde relecture du retour a lus**, chacun joué. Ils disent ce qui doit rester vrai, sans rien savoir du
//! remède : un mot écrit ne disparaît pas, un rideau repris ou retiré ne se rouvre pas de lui-même.

use super::partager_tests::{
    a_alice, a_qui, avec_un_rideau, avec_un_rideau_partage, ecrire, nomme, ouvrir, textes,
};
use super::retour_tests::{ferme, rentrer, revenir};
use super::rideau_retour::{deux_tours, dit_a_la_salle, dit_ici, rien_sans_porte};
use super::*;
use crate::store::Ouverture;
use crate::types::Annotation;

fn titrer(s: &mut Store, titre: &str) {
    let main = s.project.boards[0].id.clone();
    s.update_annotation(&main, "m", |a| {
        if let Annotation::Membrane { text, .. } = a {
            *text = Some(titre.into());
        }
    });
}

/// **1. Bob a changé loin de la salle le titre de la membrane où vit le rideau d'Alice**, elle aussi : ce qu'il a écrit d'autre
/// arrive quand même chez elle, et le rideau n'a qu'une porte.
#[test]
fn trou_1_un_titre_croise_n_ecarte_pas_tout_le_retour() {
    let (mut salle, mut alice, bob, _) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut bob = ferme(&bob);
    let main = bob.project.boards[0].id.clone();
    titrer(&mut bob, "de Bob");
    ecrire(&mut bob, &main, "ecrit-loin");
    titrer(&mut alice, "d'Alice");
    salle.poster(&mut alice);
    revenir(&salle, &mut bob, vu, "k4");
    deux_tours(&mut salle, &mut [&mut bob, &mut alice]);
    assert!(dit_ici(&alice, "ecrit-loin"), "Alice ne l'a jamais reçu");
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        let portes = (s.project.boards.iter().flat_map(|b| &b.annotations))
            .filter(|a| !crate::store::rideau_ouvert::fiches_de(a).is_empty());
        assert_eq!(portes.count(), 1, "{qui} : une porte, une seule");
    }
}

/// **2. Un rideau né dans un onglet que le passé commun n'a pas, repris loin de la salle** : après le retour, il est repris, ou
/// peut l'être.
#[test]
fn trou_2_une_reprise_faite_loin_reste_possible() {
    let (mut salle, mut alice, mut bob, _) = avec_un_rideau();
    let borne = salle.lettres.len();
    let onglet = alice.add_board("Neuf");
    alice.add_annotation(&onglet, Annotation::membrane("m9", 0.0, 0.0, 300.0, 300.0));
    let t = alice.creer_un_rideau("m9", a_alice(), 2).unwrap();
    ecrire(&mut alice, &t, "dedans");
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&bob, "dedans"), "aveugle");
    let mut alice = ferme(&alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    revenir(&salle, &mut alice, borne, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    if a_qui(&alice, &t) != Some(Ouverture::MoiSeul) {
        ouvrir(&mut alice, &t, Ouverture::MoiSeul);
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    }
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert!(!dit_ici(&bob, "dedans"), "il est encore chez Bob");
}

/// **3. Repris loin de la salle, écrit, revenu** : `Ctrl+Z` n'efface pas ce qui a été écrit fermé, et ne l'envoie pas.
#[test]
fn trou_3_annuler_apres_le_retour_garde_ce_qui_est_ecrit_ferme() {
    let (mut salle, alice, mut bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    let main = alice.project.boards[0].id.clone();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    rentrer(&salle, &mut alice, vu, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    ecrire(&mut alice, &t, "seule");
    ecrire(&mut alice, &main, "ailleurs");
    assert!(dit_ici(&alice, "seule"), "aveugle");
    alice.undo();
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&alice, "seule"), "Ctrl+Z l'a effacé");
    assert!(!dit_a_la_salle(&salle, "seule"));
}

/// **4. Repris, puis retiré avec sa membrane** : `Ctrl+Z` ne le rouvre à personne. Tant que sa reprise attend, il ne se retire
/// pas.
#[test]
fn trou_4_annuler_ne_rouvre_pas_un_rideau_repris_puis_retire() {
    let (mut salle, alice, mut bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    let main = alice.project.boards[0].id.clone();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    alice.remove_annotations(&main, &["m"]);
    assert!(textes(&alice, &t).is_some(), "il attend");
    rentrer(&salle, &mut alice, vu, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    alice.remove_annotations(&main, &["m"]);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&alice, &t), None);
    while alice.undo() {
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert_eq!(textes(&bob, &t), None, "Ctrl+Z l'a rouvert à Bob");
    }
    assert!(textes(&alice, &t).is_some(), "il est revenu à elle");
}

/// **5. Une borne basse, et le rideau retiré loin de la salle avec sa membrane** : il ne revient pas.
#[test]
fn trou_5_une_borne_basse_ne_ramene_pas_un_rideau_retire() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let borne = salle.lettres.len();
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let mut alice = ferme(&alice);
    let main = alice.project.boards[0].id.clone();
    alice.en_l_emportant(|s| s.remove_annotations(&main, &["m"]));
    assert_eq!(textes(&alice, &t), None, "aveugle");
    revenir(&salle, &mut alice, borne, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        assert_eq!(textes(s, &t), None, "{qui} l'a encore : {}", nomme(s, &t));
        rien_sans_porte(s, qui);
    }
}

/// **Un onglet créé puis défait par la Time Machine, pas encore parti, quand la lettre d'un autre arrive** : il ne revient pas.
#[test]
fn onglet_defait_avant_de_partir_ne_revient_pas() {
    for avec_note in [false, true] {
        for (retirer, deux) in [(false, false), (true, false), (true, true)] {
            let (mut salle, mut alice, mut bob) = super::tests::depart();
            let main = alice.project.boards[0].id.clone();
            let avant = alice.project.clone();
            let onglet = alice.add_board("Neuf");
            if avec_note {
                alice.add_annotation(&onglet, Annotation::text("n", 0.0, 0.0, "n"));
            }
            if deux {
                alice.partager_les_gestes();
            }
            match retirer {
                true => assert!(alice.try_remove_board(&onglet).is_ok()),
                false => super::rideau_scenes::remonter(&mut alice, &avant),
            }
            ecrire(&mut bob, &main, "de-bob");
            salle.poster(&mut bob);
            salle.livrer(&mut alice);
            let cas = format!("note {avec_note}, retirer {retirer}, deux {deux}");
            assert_eq!(
                alice.project.boards.len(),
                1,
                "{cas} : après la lettre de Bob"
            );
            deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
            assert_eq!(alice.project.boards.len(), 1, "{cas} : à la fin");
            assert_eq!(bob.project.boards.len(), 1, "{cas} : chez Bob");
        }
    }
}
