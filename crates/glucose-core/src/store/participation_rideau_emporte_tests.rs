//! **Un rideau supprimé emporte ce qui y naissait** : Alice y pose un dossier ou y ouvre un rideau, pendant que son autre appareil
//! retire la membrane. Personne n'en garde un onglet ; chez elle, tout est là, fermé.

use super::partager_tests::{avec_un_rideau, avec_un_rideau_partage, ecrire, nomme, ouvrir};
use super::retour_tests::{ferme, rentrer};
use super::rideau_attente::avec_un_rideau_dedans;
use super::rideau_retour::{deux_tours, dit_ici};
use super::tests::Salle;
use super::*;
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::store::rideau_ouvert::fiches;
use crate::store::Ouverture;
use crate::types::CanvasFolder;

/// La salle, l'appareil d'Alice qui a ouvert le rideau, son autre appareil, Bob, et le rideau.
fn a_trois() -> (Salle, [Store; 3], String) {
    let (salle, alice, bob, t) = avec_un_rideau_partage();
    let mut mobile = salle.rejoindre("m2", true);
    mobile.proprietaire = Some("Alice".into());
    (salle, [alice, mobile, bob], t)
}

/// L'autre appareil retire la membrane ; sa lettre passe avant celles d'Alice.
fn retirer_la_membrane(salle: &mut Salle, mobile: &mut Store) {
    let main = mobile.project.boards[0].id.clone();
    mobile.en_l_emportant(|s| s.remove_annotations(&main, &["m"]));
    assert!(!mobile
        .project
        .boards
        .iter()
        .any(|b| ouvert_dit(&b.id).is_some()));
    salle.poster(mobile);
}

fn tout_arrive(salle: &mut Salle, tous: &mut [Store; 3]) {
    let [alice, mobile, bob] = tous;
    deux_tours(salle, &mut [alice, mobile, bob]);
}

/// Chacun a le même canevas, un seul onglet, aucun rideau ouvert ; Alice garde `mots`.
fn rien_ne_reste_ouvert(salle: &Salle, [alice, mobile, bob]: &[Store; 3], mots: &[&str]) {
    let neuve = salle.rejoindre("z9", true);
    for (s, qui) in [
        (alice, "Alice"),
        (mobile, "mobile"),
        (bob, "Bob"),
        (&neuve, "neuve"),
    ] {
        assert_eq!(s.onglets().count(), 1, "un onglet de plus, {qui}");
        let ouverts = (s.project.boards.iter()).filter(|b| ouvert_dit(&b.id).is_some());
        assert_eq!(ouverts.count(), 0, "un rideau ouvert, {qui}");
        let main = &s.project.boards[0].annotations;
        assert!(!main.iter().any(|a| a.id() == "m2"), "sa membrane, {qui}");
    }
    for mot in mots {
        assert!(dit_ici(alice, mot), "{mot} perdu");
        assert!(!dit_ici(bob, mot), "{mot} chez Bob");
    }
}

#[test]
fn emporte_1_un_dossier_ne_dans_un_rideau_supprime() {
    let (mut salle, mut tous, t) = a_trois();
    retirer_la_membrane(&mut salle, &mut tous[1]);
    let alice = &mut tous[0];
    let la = nomme(alice, &t);
    alice.create_folder(&la, CanvasFolder::new("d", "Dossier", ""));
    let b = alice.project.boards.iter().find(|b| b.id == la).unwrap();
    let dedans = b.folders[0].child_board_id.clone();
    ecrire(alice, &dedans, "au-dossier");
    tout_arrive(&mut salle, &mut tous);
    rien_ne_reste_ouvert(&salle, &tous, &["au-dossier"]);
}

/// La lettre qui ouvre celui du dedans arrive après la suppression, ou juste avant sans que l'autre appareil l'ait lue.
#[test]
fn emporte_2_un_rideau_ouvert_dans_un_rideau_supprime() {
    for su_trop_tard in [false, true] {
        let (mut salle, mut tous, t) = a_trois();
        let dedans = avec_un_rideau_dedans(&mut tous[0], &t);
        tout_arrive(&mut salle, &mut tous);
        assert!(ouvrir(&mut tous[0], &dedans, Ouverture::Montre));
        if su_trop_tard {
            salle.poster(&mut tous[0]);
        }
        retirer_la_membrane(&mut salle, &mut tous[1]);
        tout_arrive(&mut salle, &mut tous);
        rien_ne_reste_ouvert(&salle, &tous, &["au-fond"]);
    }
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

/// Un dossier retiré de mon rideau ouvert pendant que Glucose est loin de la salle : au retour, il part, même si la salle en a
/// appris davantage que mon fichier n'en est sûr.
#[test]
fn emporte_5_un_dossier_retire_loin_de_la_salle_part_au_retour() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let la = nomme(&alice, &t);
    alice.create_folder(&la, CanvasFolder::new("d", "Dossier", ""));
    let b = alice.project.boards.iter().find(|b| b.id == la).unwrap();
    let dedans = b.folders[0].child_board_id.clone();
    ecrire(&mut alice, &dedans, "avant");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let sur = salle.lettres.len();
    ecrire(&mut alice, &dedans, "apres");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&bob, "apres"), "aveugle");
    let mut alice = ferme(&alice);
    alice.remove_folders(&la, &["d"]);
    let conflits = rentrer(&salle, &mut alice, sur, "a9");
    assert!(conflits.is_empty(), "{conflits:?}");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        assert_eq!(s.onglets().count(), 1, "un onglet de plus, {qui}");
        assert!(!dit_ici(s, "avant") && !dit_ici(s, "apres"), "resté, {qui}");
        assert!(dit_ici(s, "ferme"), "le rideau, {qui}");
    }
}
