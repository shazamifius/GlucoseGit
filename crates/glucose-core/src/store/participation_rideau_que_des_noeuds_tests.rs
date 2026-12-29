//! **Un rideau ouvert ne contient que des nœuds**, et sa membrane est à tous : ni rideau ni dossier dedans, par aucun chemin.

use super::partager_tests::{
    a_alice, a_qui, avec_un_rideau, avec_un_rideau_partage, ecrire, jusqu_au_bout, nomme, ouvrir,
    textes,
};
use super::rideau_retour::{deux_tours, dit_ici};
use super::rideau_scenes::remonter;
use super::*;
use crate::store::interdit::{ecarter, mal_range};
use crate::store::journal::partage::EditionPartagee;
use crate::store::journal::{Edit, Slot};
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::store::{Ouverture, Retenue};
use crate::types::{Annotation, Board, CanvasFolder};

/// Un dossier posé loin des textes : sur eux, il les prendrait.
fn dossier(s: &mut Store, t: &str) {
    let mut d = CanvasFolder::new("d", "Dossier", "");
    d.x = 5000.0;
    s.create_folder(&nomme(s, t), d);
}

fn membrane(s: &mut Store, t: &str) {
    let elle = Annotation::membrane("m2", 0.0, 1000.0, 200.0, 200.0);
    s.add_annotation(&nomme(s, t), elle);
}

/// Le rideau `t` d'Alice est ouvert, et rien que des nœuds : un seul tableau porte son nom.
fn que_des_noeuds(s: &Store, t: &str) {
    let la = nomme(s, t);
    let siens = (s.project.boards.iter()).filter(|b| ouvert_dit(&b.id) == Some(&la));
    assert_eq!(siens.count(), 1, "un tableau de plus sous ce nom");
    assert!(s.board(&la).unwrap().folders.is_empty(), "un dossier");
    assert!(s.rideaux_de("m2").is_empty(), "un rideau");
}

/// Fermé, il contient un dossier, ou un rideau : il ne s'ouvre pas, et dit pourquoi. Vidé d'eux, il s'ouvre.
#[test]
fn noeuds_1_un_rideau_qui_contient_autre_chose_ne_s_ouvre_pas() {
    for un_dossier in [true, false] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
        let la = nomme(&alice, &t);
        match un_dossier {
            true => dossier(&mut alice, &t),
            false => {
                membrane(&mut alice, &t);
                alice.creer_un_rideau("m2", a_alice(), 2).unwrap();
            }
        }
        assert!(!ouvrir(&mut alice, &t, Ouverture::Montre));
        let retenu = alice.ce_qui_le_retient(&la);
        assert_eq!(retenu, Some(Retenue::PasQueDesNoeuds));
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert_eq!(bob.project.boards.len(), 1, "quelque chose est parti");
        match un_dossier {
            true => alice.remove_folders(&la, &["d"]),
            false => alice.remove_annotations(&la, &["m2"]),
        };
        assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(dit_ici(&bob, "ferme"));
    }
}

/// Ouvert, un dossier ou un rideau s'y refuse, entier, et le dit ; une membrane sans rideau est un nœud comme un autre.
#[test]
fn noeuds_2_rien_d_autre_ne_s_y_pose() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let avant = alice.project.clone();
    dossier(&mut alice, &t);
    assert_eq!(alice.rideau_retenu.take(), Some(Retenue::RienQueDesNoeuds));
    assert_eq!(alice.project, avant, "le geste refusé a laissé une trace");
    membrane(&mut alice, &t);
    assert_eq!(alice.rideau_retenu.take(), None);
    assert!(alice.creer_un_rideau("m2", a_alice(), 2).is_err());
    assert_eq!(alice.rideau_retenu.take(), Some(Retenue::RienQueDesNoeuds));
    que_des_noeuds(&alice, &t);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(textes(&bob, &t).unwrap().contains(&"m2".to_string()));
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(alice.creer_un_rideau("m2", a_alice(), 3).is_ok(), "fermé");
}

/// `Ctrl+Z` et la Time Machine n'y ramènent pas le dossier d'avant l'ouverture : le rideau reste tel qu'aujourd'hui.
#[test]
fn noeuds_3_le_passe_n_y_ramene_pas_un_dossier() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    dossier(&mut alice, &t);
    let alors = alice.project.clone();
    alice.remove_folders(&nomme(&alice, &t), &["d"]);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    ecrire(&mut alice, &t, "ouvert");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    remonter(&mut alice, &alors);
    que_des_noeuds(&alice, &t);
    assert!(dit_ici(&alice, "ouvert"));
    jusqu_au_bout(&mut alice, Store::undo, |alice| {
        if a_qui(alice, &t) == Some(Ouverture::Montre) {
            que_des_noeuds(alice, &t);
        }
        deux_tours(&mut salle, &mut [alice, &mut bob]);
    });
    // Tout est défait, jusqu'à la naissance du rideau.
    assert_eq!(a_qui(&alice, &t), None);
    assert_eq!(bob.project.boards.len(), 1);
}

/// La même règle à la lecture d'une lettre : un Glucose qui ne la suit pas n'y met rien, et ne range pas un rideau ouvert ailleurs.
#[test]
fn noeuds_4_une_lettre_qui_n_obeit_pas_s_ecarte() {
    let (_salle, alice, _bob, t) = avec_un_rideau_partage();
    let la = nomme(&alice, &t);
    let elle = alice.project.boards[0].annotation("m").unwrap().clone();
    let lettre = |edit| GestePartage {
        editions: vec![EditionPartagee::Telle(edit)],
    };
    let pose = |tableau: &str, note: &Annotation| {
        lettre(Edit::Annotation {
            board: tableau.into(),
            slot: Slot::inserted(0, note.clone()),
        })
    };
    let un_dossier = lettre(Edit::Folder {
        board: la.clone(),
        slot: Slot::inserted(0, CanvasFolder::new("d", "Dossier", "board-x")),
    });
    let un_tableau = lettre(Edit::Board {
        slot: Slot::inserted(1, Board::new(format!("{la}/9"), "Dossier")),
    });
    let cas = [
        (un_dossier, Retenue::RienQueDesNoeuds),
        (un_tableau, Retenue::RienQueDesNoeuds),
        (pose(&la, &elle), Retenue::RienQueDesNoeuds),
        (pose("ici-x", &elle), Retenue::OuvertDansUnRideau),
    ];
    let elle_meme = (alice.appareil.as_str(), Some("Alice"));
    for (lettre, retenue) in cas {
        assert_eq!(mal_range(lettre.touches()), Some(retenue), "{lettre:?}");
        assert!(ecarter(lettre, elle_meme).editions.is_empty());
    }
    let un_mot = pose(&la, &Annotation::text("x", 0.0, 0.0, "x"));
    assert!(
        !ecarter(un_mot, elle_meme).editions.is_empty(),
        "un nœud passe"
    );
}
