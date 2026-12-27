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

/// **Alice remonte avant l'onglet où Bob a son rideau, puis se reprend ; Bob ouvre alors ce rideau à tous.** La membrane, revenue
/// chez Bob dans un autre onglet, y est en double : Alice l'en retire, avec le rideau qu'elle vient de recevoir. Dite avec sa
/// fiche, tous écartaient cette lettre : la membrane restait en double chez Bob, et pas chez elle (🐞 392).
#[test]
fn emporte_6_se_reprendre_pendant_qu_un_autre_ouvre_son_rideau_vaut_pour_tous() {
    let (mut salle, mut alice, mut bob) = super::tests::depart();
    bob.proprietaire = Some("Bob".into());
    let avant = alice.project.clone();
    let b = alice.add_board("B");
    alice.add_annotation(&b, Annotation::membrane("n", 0.0, 0.0, 400.0, 300.0));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let lui = crate::curtain_model::CurtainOwner {
        id: "Bob".into(),
        name: "Bob".into(),
        color: "#ff0000".into(),
    };
    let t = bob.creer_un_rideau("n", lui, 2).unwrap();
    ecrire(&mut bob, &t, "de-bob");
    super::rideau_singe::remonter(&mut alice, &avant);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let ailleurs = bob.membrane_du_rideau(&t).expect("sa porte").0.to_string();
    assert_ne!(ailleurs, b, "aveugle : la membrane n'est pas revenue");
    assert!(alice.undo());
    salle.poster(&mut alice);
    assert!(ouvrir(&mut bob, &t, Ouverture::Montre));
    salle.poster(&mut bob);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let ou = |s: &Store| -> Vec<String> {
        let la = |x: &&crate::types::Board| x.annotations.iter().any(|a| a.id() == "n");
        (s.project.boards.iter().filter(la).map(|x| x.id.clone())).collect()
    };
    let empreintes = |s: &Store| crate::salle::empreinte::empreintes(&s.project);
    assert_eq!(empreintes(&alice), empreintes(&bob), "leurs empreintes");
    assert_eq!(ou(&alice), ou(&bob), "les deux écrans diffèrent");
    assert_eq!(ou(&bob).len(), 1, "la membrane est en double");
    for s in [&alice, &bob] {
        assert!(dit_ici(s, "de-bob"), "le mot de Bob s'est perdu");
        let ouvertes =
            fiches(&s.project).filter(|c| c.board_id.as_deref().and_then(ouvert_dit).is_some());
        assert_eq!(ouvertes.count(), 1, "son rideau n'a plus sa porte");
    }
}

/// **Ce que tous écarteraient ne vaut pas chez soi seul** (🐞 392) : un geste qui aurait échappé à la main se défait avant de partir,
/// et l'interface dit de qui est le rideau.
#[test]
fn emporte_12_un_geste_que_tous_ecarteraient_se_defait_ici() {
    let (_, _, mut bob, t) = avec_un_rideau_partage();
    let t = super::partager_tests::nomme(&bob, &t);
    let avant = bob.project.boards.clone();
    let note = Annotation::text("intrus", 0.0, 0.0, "x");
    let b = bob.project.boards.iter_mut().find(|b| b.id == t).unwrap();
    let slot = crate::store::journal::Slot::inserted(b.annotations.len(), note.clone());
    b.annotations.push(note);
    bob.journal.begin();
    let board = t.clone();
    (bob.journal).record(crate::store::journal::Edit::Annotation { board, slot });
    bob.journal.end();
    bob.partager_les_gestes();
    assert_eq!(bob.project.boards, avant, "il est resté chez lui seul");
    assert!(bob.prendre_les_sortants().is_empty(), "il est parti");
    assert_eq!(bob.rideau_refuse.as_deref(), Some(t.as_str()));
    assert_eq!(
        std::mem::take(&mut bob.partage.as_mut().unwrap().ecartes),
        1
    );
}
