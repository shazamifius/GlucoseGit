//! **Un rideau supprimé, puis rendu**, et celui qu'on reprend sans savoir où sa membrane est allée.

use super::partager_tests::{a_alice, avec_un_rideau, avec_un_rideau_partage, ecrire, ouvrir};
use super::rideau_retour::{deux_tours, dit_ici};
use super::tests::Salle;
use super::*;
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::store::rideau_ouvert::fiches;
use crate::store::Ouverture;
use crate::types::Annotation;

/// La salle, l'appareil d'Alice qui a ouvert le rideau, son autre appareil, Bob, et le rideau.
fn a_trois() -> (Salle, [Store; 3], String) {
    let (salle, alice, bob, t) = avec_un_rideau_partage();
    let mut mobile = salle.rejoindre("m2", true);
    mobile.proprietaire = Some("Alice".into());
    (salle, [alice, mobile, bob], t)
}

fn tout_arrive(salle: &mut Salle, tous: &mut [Store; 3]) {
    let [alice, mobile, bob] = tous;
    deux_tours(salle, &mut [alice, mobile, bob]);
}

/// Celle qui l'a ouvert retire sa membrane, puis se reprend : `Ctrl+Z` le rend à tous, et ce qu'elle y pose ensuite arrive.
#[test]
fn emporte_3_un_rideau_supprime_puis_rendu_vit_encore() {
    let (mut salle, mut tous, t) = a_trois();
    let main = tous[0].project.boards[0].id.clone();
    tous[0].remove_annotations(&main, &["m"]);
    tout_arrive(&mut salle, &mut tous);
    assert!(!dit_ici(&tous[2], "ferme"), "aveugle");
    assert!(tous[0].undo());
    ecrire(&mut tous[0], &t, "apres");
    tout_arrive(&mut salle, &mut tous);
    for s in &tous {
        assert!(dit_ici(s, "ferme") && dit_ici(s, "apres"));
    }
}

/// Bob supprime l'onglet où est la membrane ; Alice, qui ne l'a pas reçu, y ouvre son rideau puis le reprend. La membrane est
/// revenue ailleurs : la fiche du rideau n'y reste pas.
#[test]
fn emporte_4_repris_sans_savoir_ou_sa_membrane_est_allee() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let main = alice.project.boards[0].id.clone();
    alice.add_board("B");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(bob.try_remove_board(&main).is_ok());
    salle.poster(&mut bob);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    salle.poster(&mut alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        let ouvertes =
            fiches(&s.project).filter(|c| c.board_id.as_deref().and_then(ouvert_dit).is_some());
        assert_eq!(ouvertes.count(), 0, "une fiche sans rideau, {qui}");
    }
    assert!(dit_ici(&alice, "ferme"));
}

/// **Bob supprime l'onglet où elle vient de créer un rideau personnel** : la membrane revient ailleurs, pour lui. Elle fait
/// `Ctrl+Z`, Bob retire cette membrane où rien ne se voit plus, et elle fait `Ctrl+Y` : le rideau refait retrouve une porte, au
/// lieu de devenir un onglet que personne n'a créé.
#[test]
fn emporte_5_un_rideau_refait_apres_la_mort_de_son_onglet_garde_une_porte() {
    let (mut salle, mut alice, mut bob, _) = avec_un_rideau();
    let b = alice.add_board("B");
    alice.add_annotation(&b, Annotation::membrane("n", 0.0, 0.0, 400.0, 300.0));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let t = alice.creer_un_rideau("n", a_alice(), 2).unwrap();
    assert!(bob.try_remove_board(&b).is_ok());
    deux_tours(&mut salle, &mut [&mut bob, &mut alice]);
    let (ailleurs, _) = alice.membrane_du_rideau(&t).expect("sa porte est revenue");
    let ailleurs = ailleurs.to_string();
    let onglets = alice.onglets().count();
    assert!(alice.undo());
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    bob.remove_annotations(&ailleurs, &["n"]);
    deux_tours(&mut salle, &mut [&mut bob, &mut alice]);
    assert!(
        alice.project.annotation(&ailleurs, "n").is_none(),
        "aveugle"
    );
    assert!(alice.redo());
    assert!(alice.project.boards.iter().any(|x| x.id == t), "refait");
    assert!(alice.membrane_du_rideau(&t).is_some(), "sans porte");
    assert_eq!(alice.onglets().count(), onglets, "il est devenu un onglet");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(!dit_ici(&bob, &t), "il est parti chez Bob");
}
