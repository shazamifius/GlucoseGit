//! **Un rideau supprimé, puis rendu**, et celui qu'on reprend sans savoir où sa membrane est allée.

use super::partager_tests::{avec_un_rideau, avec_un_rideau_partage, ecrire, ouvrir};
use super::rideau_retour::{deux_tours, dit_ici};
use super::tests::Salle;
use super::*;
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::store::rideau_ouvert::fiches;
use crate::store::Ouverture;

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
