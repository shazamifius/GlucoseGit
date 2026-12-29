//! **Un rideau personnel garde sa porte** quand un autre remonte le temps, et celui qui l'a perdue son secret (🐞 387, fiche 603).

use super::partager_tests::{echanger, ecrire, jusqu_au_bout, textes};
use super::retour_tests::{ferme, rentrer};
use super::rideau_scenes::{dit, remonter};
use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::journal::{Edit, Slot};
use crate::store::noms_de_tableaux::est_d_ici;
use crate::store::rideau_ouvert::fiches_de;
use crate::types::{Annotation, CanvasFolder};

/// Bob ouvre un onglet et sa membrane, Alice y fait un rideau et y écrit ; Bob remonte avant l'onglet, puis après.
fn remontee() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.proprietaire = Some("Alice".into());
    bob.proprietaire = Some("Bob".into());
    let avant = bob.project.clone();
    let onglet = bob.add_board("Neuf");
    bob.add_annotation(&onglet, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let apres = bob.project.clone();
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let elle = CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    };
    let t = alice.creer_un_rideau("m", elle, 1).unwrap();
    ecrire(&mut alice, &t, "motsecret");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    remonter(&mut bob, &avant);
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    remonter(&mut bob, &apres);
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    (salle, alice, bob, t)
}

/// La même, sa porte perdue : une version d'avant la perdait là.
fn orpheline() -> (Salle, Store, Store, String) {
    let (salle, mut alice, bob, t) = remontee();
    perdre_la_porte(&mut alice);
    (salle, alice, bob, t)
}

fn perdre_la_porte(alice: &mut Store) {
    alice.sans_le_dire(|s| {
        s.changer_d_un_bloc(|p| {
            for a in p.boards.iter_mut().flat_map(|b| &mut b.annotations) {
                if let Annotation::Membrane { curtains, .. } = a {
                    curtains.clear();
                }
            }
        });
    });
}

/// **Bob remonte avant l'onglet, puis après** : la membrane d'Alice, revenue ailleurs entre-temps, se range dans la sienne, et son
/// rideau s'ouvre de là. Bob n'en voit rien.
#[test]
fn porte_387_elle_reste_quand_un_autre_remonte_le_temps() {
    let (salle, alice, bob, t) = remontee();
    let onglet = (alice.onglets())
        .find(|(_, nom, _)| *nom == "Neuf")
        .map(|(id, ..)| id.to_string());
    let porte = alice.membrane_du_rideau(&t);
    assert_eq!(porte, onglet.as_deref().map(|b| (b, "m")));
    assert!(alice.onglets().all(|(id, ..)| id != t), "plus un onglet");
    let membranes = |s: &Store| {
        let notes = s.project.boards.iter().flat_map(|b| &b.annotations);
        notes.filter(|a| a.id() == "m").count()
    };
    assert_eq!((membranes(&alice), membranes(&bob)), (1, 1));
    assert_eq!(textes(&alice, &t), Some(vec!["motsecret".to_string()]));
    assert!(!dit(&salle, "secret") && !dit(&salle, &t));
}

#[test]
fn sans_porte_387_le_secret_tient() {
    let (mut salle, mut alice, mut bob, t) = orpheline();
    assert!(alice.membrane_du_rideau(&t).is_none(), "l'orpheline du 387");
    assert!(est_d_ici(&t));
    assert!(alice.onglets().any(|(id, ..)| id == t), "elle s'ouvre");
    alice.rename_board(&t, "nomsecret");
    ecrire(&mut alice, &t, "suitesecret");
    let main = alice.project.boards[0].id.clone();
    alice.try_move_board(&t, Some(&main)).unwrap();
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    ecrire(&mut alice, &t, "loinsecret");
    alice.rename_board(&t, "nomloinsecret");
    rentrer(&salle, &mut alice, vu, "a8");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    jusqu_au_bout(&mut alice, Store::undo, |_| ());
    jusqu_au_bout(&mut alice, Store::redo, |_| ());
    ecrire(&mut alice, &main, "publique");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit(&salle, "publique"));
    assert!(!dit(&salle, "secret"));
    assert!(!dit(&salle, &t));
    let carole = salle.rejoindre("z9", true);
    for s in [&bob, &carole] {
        assert!(!format!("{:?}", s.project).contains("secret"));
        assert!(!format!("{:?}", s.project).contains(&t));
    }
}

/// Ce que l'histoire d'Alice a vu des portes, geste après geste.
fn vues(alice: &mut Store) -> PortesVues {
    let mut vues = PortesVues::default();
    for t in alice.journal.prendre_les_ecrits() {
        vues.suivre(&t.edits);
    }
    vues
}

/// **Celui qui l'a déjà perdue la retrouve** : dans sa membrane si elle est là, sinon elle revient à sa place. Les autres n'en
/// apprennent rien, `Ctrl+Z` ne la reprend pas, et relire l'histoire une seconde fois ne change rien.
#[test]
fn porte_387_un_rideau_qui_l_a_perdue_la_retrouve() {
    for membrane_partie in [false, true] {
        let (mut salle, mut alice, mut bob, t) = orpheline();
        let onglet = |s: &Store| {
            s.project
                .boards
                .iter()
                .find(|b| b.name == "Neuf")
                .map(|b| b.id.clone())
        };
        let neuf = onglet(&alice).expect("l'onglet de Bob");
        if membrane_partie {
            alice.remove_annotations(&neuf, &["m"]);
            echanger(&mut salle, &mut [&mut alice, &mut bob]);
        }
        let vues = vues(&mut alice);
        let pas = alice.rang_d_annulation();
        assert_eq!(alice.rendre_les_portes_perdues(&vues), 1);
        assert_eq!(alice.rang_d_annulation(), pas, "hors de sa pile");
        assert_eq!(alice.membrane_du_rideau(&t), Some((neuf.as_str(), "m")));
        assert!(alice.onglets().all(|(id, ..)| id != t), "plus un onglet");
        assert_eq!(textes(&alice, &t), Some(vec!["motsecret".to_string()]));
        assert_eq!(alice.rendre_les_portes_perdues(&vues), 0, "une fois");
        ecrire(&mut alice, &t, "suitesecret");
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(!dit(&salle, "secret") && !dit(&salle, &t));
        let chez_bob = bob.project.annotation(&neuf, "m").expect("la membrane");
        assert!(fiches_de(chez_bob).is_empty(), "Bob voit le rideau");
    }
}

/// **Le geste qui l'a retirée suffit** : la membrane seule, ou l'onglet entier avec elle. Le reste a pu naître avant l'histoire du
/// fichier.
#[test]
fn porte_387_le_geste_qui_la_retire_la_dit() {
    let (_, mut alice, _, t) = remontee();
    let i = (alice.project.boards.iter()).position(|b| b.name == "Neuf");
    let onglet = alice.project.boards[i.expect("l'onglet")].clone();
    let j = onglet.annotations.iter().position(|a| a.id() == "m");
    let j = j.expect("la membrane");
    let retraits = [
        Edit::Annotation {
            board: onglet.id.clone(),
            slot: Slot::removed(j, onglet.annotations[j].clone()),
        },
        Edit::Board {
            slot: Slot::removed(i.unwrap(), onglet.clone()),
        },
    ];
    for retrait in retraits {
        perdre_la_porte(&mut alice);
        assert!(alice.membrane_du_rideau(&t).is_none());
        let mut vues = PortesVues::default();
        vues.suivre(&[retrait]);
        assert_eq!(alice.rendre_les_portes_perdues(&vues), 1);
        assert_eq!(
            alice.membrane_du_rideau(&t),
            Some((onglet.id.as_str(), "m"))
        );
    }
}

/// **Rangé depuis dans un dossier, il s'ouvre de là, et y reste** ; celui d'un autre n'est pas à moi.
#[test]
fn porte_387_ce_qui_s_ouvre_ou_n_est_pas_a_moi_ne_bouge_pas() {
    let (_, mut alice, _, t) = orpheline();
    let vues = vues(&mut alice);
    alice.proprietaire = Some("Carole".into());
    assert_eq!(alice.rendre_les_portes_perdues(&vues), 0, "celui d'Alice");
    alice.proprietaire = Some("Alice".into());
    let main = alice.project.boards[0].id.clone();
    alice.sans_le_dire(|s| {
        s.changer_d_un_bloc(|p| {
            let dossier = CanvasFolder::new("d", "Rideau", &t);
            p.boards[0].folders.push(dossier);
        });
    });
    assert!(main == alice.racine_de(&t), "il s'ouvre");
    assert_eq!(alice.rendre_les_portes_perdues(&vues), 0, "dans un dossier");
    assert!(alice.membrane_du_rideau(&t).is_none());
}
