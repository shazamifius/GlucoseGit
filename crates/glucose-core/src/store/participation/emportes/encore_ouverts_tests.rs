//! 🐞 506 et 507 : à deux, le canevas garde un onglet, et ce qu'un dossier ouvre encore reste.

use super::{onglets, ouverts, OngletRendu};
use crate::store::participation::retour_tests::{ferme, revenir};
use crate::store::participation::rideau_retour::deux_tours;
use crate::store::participation::tests::{depart, Salle};
use crate::store::Store;
use crate::types::{Annotation, CanvasFolder};

const T: &str = "main";

fn poser(s: &mut Store, tableau: &str, id: &str) {
    s.add_annotation(tableau, Annotation::text(id, 0.0, 0.0, id));
}

/// Un dossier « archive » sur l'onglet, avec un texte et un dossier dedans. Rend le tableau qu'il ouvre.
fn avec_un_dossier(s: &mut Store) -> String {
    let mut d = CanvasFolder::new("d", "archive", "");
    d.x = 3000.0;
    s.create_folder(T, d);
    s.project.boards[0].folders[0].child_board_id.clone()
}

fn son_miroir(s: &mut Store) {
    assert!(s.try_mirror_folder(T, "d", 6000.0, 0.0).is_ok());
}

/// Où vit ce nœud, chez lui.
fn ou(s: &Store, id: &str) -> Vec<String> {
    let la = s.project.boards.iter().filter(|b| {
        b.annotations.iter().any(|a| a.id() == id) || b.folders.iter().any(|d| d.id == id)
    });
    la.map(|b| b.id.clone()).collect()
}

/// Les mêmes écrans, un onglet au moins, et aucun dossier qui n'ouvre rien.
fn tient(qui: &[&Store], quoi: &str) {
    let dit = |s: &Store| format!("{:?}", s.project.boards);
    for s in qui {
        assert_eq!(dit(s), dit(qui[0]), "{quoi} : les écrans");
        let boards = &s.project.boards;
        assert!(!onglets(boards).is_empty(), "{quoi} : plus aucun onglet");
        for t in ouverts(boards.iter()) {
            assert!(
                boards.iter().any(|b| b.id == t),
                "{quoi} : {t} n'ouvre rien"
            );
        }
    }
}

fn rendus(s: &mut Store) -> Vec<OngletRendu> {
    std::mem::take(&mut s.partage.as_mut().expect("partagé").rendus)
}

/// Deux onglets, un texte dans chacun.
fn deux_onglets() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, mut bob) = depart();
    let b = alice.add_board("B");
    poser(&mut alice, T, "dans-a");
    poser(&mut alice, &b, "dans-b");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    (salle, alice, bob, b)
}

/// **Chacun supprime l'un des deux derniers onglets** : celui de la dernière lettre revient chez tous, avec les mots que l'autre y
/// avait mis sans qu'on les ait vus. Un seul des deux l'apprend.
#[test]
fn bug_506_le_dernier_onglet_revient_avec_ses_mots() {
    for alice_d_abord in [true, false] {
        let (mut salle, mut alice, mut bob, b) = deux_onglets();
        let quoi = format!("alice d'abord : {alice_d_abord}");
        poser(&mut alice, &b, "neuf-b");
        poser(&mut bob, T, "neuf-a");
        assert!(alice.try_remove_board(T).is_ok());
        assert!(bob.try_remove_board(&b).is_ok());
        match alice_d_abord {
            true => {
                salle.poster(&mut alice);
                salle.poster(&mut bob);
            }
            false => {
                salle.poster(&mut bob);
                salle.poster(&mut alice);
            }
        }
        for _ in 0..3 {
            deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        }
        tient(&[&alice, &bob], &quoi);
        let (reste, mots) = match alice_d_abord {
            true => (b.as_str(), ["dans-b", "neuf-b"]),
            false => (T, ["dans-a", "neuf-a"]),
        };
        assert_eq!(onglets(&alice.project.boards), [reste], "{quoi}");
        for m in mots {
            assert_eq!(ou(&alice, m), [reste], "{quoi} : {m}");
        }
        let dits = (rendus(&mut alice).len(), rendus(&mut bob).len());
        assert_eq!(
            dits,
            (usize::from(!alice_d_abord), usize::from(alice_d_abord))
        );
    }
}

/// **Un onglet que l'autre vient d'ajouter suffit** : rien ne revient.
#[test]
fn bug_506_un_onglet_neuf_suffit() {
    let (mut salle, mut alice, mut bob, b) = deux_onglets();
    alice.add_board("C");
    assert!(alice.try_remove_board(T).is_ok());
    assert!(bob.try_remove_board(&b).is_ok());
    salle.poster(&mut alice);
    salle.poster(&mut bob);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    tient(&[&alice, &bob], "C");
    assert_eq!(onglets(&alice.project.boards).len(), 1);
    assert!(rendus(&mut bob).is_empty());
}

/// **Mon `Ctrl+Z` sur un onglet neuf ne vide pas le canevas** : l'autre a supprimé tous les autres depuis.
#[test]
fn bug_506_annuler_garde_le_dernier_onglet() {
    let (mut salle, mut alice, mut bob) = depart();
    let c = alice.add_board("C");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(bob.try_remove_board(T).is_ok());
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    alice.undo();
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    tient(&[&alice, &bob], "Ctrl+Z");
    assert_eq!(onglets(&alice.project.boards), [c]);
    assert!(rendus(&mut alice).is_empty(), "il n'est jamais parti");
}

/// **Mon `Ctrl+Z` retire mon dossier, pas ce que le miroir d'un autre ouvre** ; et `Ctrl+Y` le rend.
#[test]
fn bug_507_annuler_garde_ce_qu_un_miroir_ouvre() {
    let (mut salle, mut alice, mut bob) = depart();
    let dedans = avec_un_dossier(&mut alice);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    son_miroir(&mut bob);
    poser(&mut bob, &dedans, "note");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(alice.undo());
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    tient(&[&alice, &bob], "Ctrl+Z");
    assert!(ou(&alice, "d").is_empty(), "mon dossier est parti");
    assert!(rendus(&mut alice).is_empty(), "le tableau, jamais");
    assert_eq!(ou(&alice, "note"), std::slice::from_ref(&dedans));
    assert!(alice.redo());
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    tient(&[&alice, &bob], "Ctrl+Y");
    assert_eq!(
        (ou(&bob, "d"), ou(&bob, "note")),
        (vec![T.into()], vec![dedans])
    );
}

/// **Le miroir se pose pendant que le dossier s'en va**, dans les deux ordres, par `Ctrl+Z` ou par une suppression : le tableau
/// reste, avec le dossier qu'il contient et les mots que l'autre venait d'y écrire.
#[test]
fn bug_507_un_miroir_croise_garde_son_tableau() {
    for (miroir_d_abord, annule) in [(true, true), (true, false), (false, true), (false, false)] {
        let quoi = format!("miroir d'abord : {miroir_d_abord}, Ctrl+Z : {annule}");
        let (mut salle, mut alice, mut bob) = depart();
        let dedans = avec_un_dossier(&mut alice);
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        bob.create_folder(&dedans, CanvasFolder::new("fond", "fond", ""));
        let fond = bob.project.boards.iter().find(|b| b.id == dedans);
        let fond = fond.expect("là").folders[0].child_board_id.clone();
        poser(&mut bob, &fond, "au-fond");
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        son_miroir(&mut bob);
        poser(&mut bob, &fond, "neuf");
        match annule {
            true => assert!(alice.undo()),
            false => alice.remove_folders(T, &["d"]),
        }
        match miroir_d_abord {
            true => {
                salle.poster(&mut bob);
                salle.poster(&mut alice);
            }
            false => {
                salle.poster(&mut alice);
                salle.poster(&mut bob);
            }
        }
        for _ in 0..3 {
            deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        }
        tient(&[&alice, &bob], &quoi);
        assert!(ou(&alice, "d").is_empty(), "{quoi} : le dossier est parti");
        assert_eq!(ou(&alice, "fond"), std::slice::from_ref(&dedans), "{quoi}");
        assert_eq!(ou(&alice, "au-fond"), std::slice::from_ref(&fond), "{quoi}");
        assert_eq!(ou(&alice, "neuf"), std::slice::from_ref(&fond), "{quoi}");
        let (chez_alice, chez_bob) = (rendus(&mut alice), rendus(&mut bob));
        let dit = [OngletRendu {
            nom: "archive".into(),
            dossier: true,
        }];
        let (celui_qui_rend, l_autre) = match miroir_d_abord {
            true => (chez_alice, chez_bob),
            false => (chez_bob, chez_alice),
        };
        assert_eq!(celui_qui_rend, dit, "{quoi}");
        assert!(l_autre.is_empty(), "{quoi}");
    }
}

/// **Glucose fermé avant que ma lettre ne revienne** : au retour, l'onglet ou le tableau revient quand même, avec ce qu'un autre y a
/// écrit depuis, et une seule fois.
#[test]
fn bug_506_507_au_retour_la_meme_regle() {
    let (mut salle, mut alice, mut bob, b) = deux_onglets();
    poser(&mut alice, &b, "neuf-b");
    assert!(alice.try_remove_board(T).is_ok());
    salle.poster(&mut alice);
    assert!(bob.try_remove_board(&b).is_ok());
    let lu = bob.borne_sure().expect("partagé") as usize;
    salle.poster(&mut bob);
    let mut bob = ferme(&bob);
    revenir(&salle, &mut bob, lu, "k3");
    assert_eq!(rendus(&mut bob).len(), 1, "il l'apprend");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    tient(&[&alice, &bob], "l'onglet");
    assert_eq!(ou(&alice, "neuf-b"), std::slice::from_ref(&b));
    let combien = salle.lettres.len();
    let mut encore = ferme(&bob);
    revenir(&salle, &mut encore, combien, "k3");
    salle.poster(&mut encore);
    assert_eq!(salle.lettres.len(), combien, "rien de plus ne part");
}

/// **Le miroir posé loin de la salle, le dossier supprimé pendant ce temps** : le retour repose le tableau.
#[test]
fn bug_507_un_miroir_pose_hors_ligne_garde_son_tableau() {
    let (mut salle, mut alice, mut bob) = depart();
    let dedans = avec_un_dossier(&mut alice);
    poser(&mut alice, &dedans, "note");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let lu = salle.lettres.len();
    let mut loin = ferme(&bob);
    son_miroir(&mut loin);
    alice.remove_folders(T, &["d"]);
    salle.poster(&mut alice);
    revenir(&salle, &mut loin, lu, "z9");
    deux_tours(&mut salle, &mut [&mut alice, &mut loin]);
    tient(&[&alice, &loin], "hors ligne");
    assert_eq!(ou(&alice, "note"), [dedans]);
}

/// **Ce que l'autre écrit dans le dossier juste avant de le supprimer revient avec lui**, sous mon miroir : ses lettres arrivent
/// ensemble, et je n'ai rien lu entre deux.
#[test]
fn bug_507_ses_derniers_mots_reviennent_sous_mon_miroir() {
    let (mut salle, mut alice, mut bob) = depart();
    let dedans = avec_un_dossier(&mut alice);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    son_miroir(&mut bob);
    bob.partager_les_gestes();
    poser(&mut alice, &dedans, "dernier");
    alice.partager_les_gestes();
    alice.remove_folders(T, &["d"]);
    salle.poster(&mut alice);
    salle.poster(&mut bob);
    for _ in 0..3 {
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    }
    tient(&[&alice, &bob], "miroir");
    assert_eq!(ou(&bob, "dernier"), [dedans]);
}
