//! 🐞 549 : **un nom donné ne se redonne jamais.** On retire le texte d'une IA, elle en pose un neuf, puis on défait le retrait :
//! ce sont deux textes, et chacun garde ses mots.

use super::tests::{depart_de, tous, Salle};
use crate::store::enclos::{Acces, Ouvre};
use crate::store::journal::suivre_l_ecriture;
use crate::store::Store;
use crate::types::{Annotation, Project};

const T: &str = "main";

/// Une membrane, et l'accès qu'elle ouvre à une IA.
fn depart() -> Project {
    let mut p = Project::new("doc");
    let m = Annotation::membrane("m", 0.0, 0.0, 4000.0, 4000.0);
    p.boards[0].annotations.push(m);
    p
}

fn acces() -> Acces {
    Acces {
        tableau: T.into(),
        reglages: vec![Ouvre {
            ecrites: vec!["m".into()],
            lues: Vec::new(),
        }],
        marque: "k7".into(),
        signature: "Meta".into(),
    }
}

/// Elle pose ce texte par sa porte, sous ce nom ou sous celui que le compteur lui donne. Rend le nom qu'elle lit.
fn elle_pose(s: &mut Store, nom: Option<&str>, mots: &str) -> String {
    let mut petit = s.petit_document(&acces()).expect("sa membrane est là");
    let id = nom.map_or_else(|| petit.store.generate_id("text"), str::to_string);
    let mut note = Annotation::text(&id, 100.0, 100.0, mots);
    note.set_membrane_id(Some("m".into()));
    let pose = petit.store.geste_d_agent(|s| {
        s.add_annotation("ici", note);
        Ok(())
    });
    assert!(pose.is_ok());
    assert!(s.rejouer_de_l_enclos(&acces(), petit).is_ok());
    id
}

/// Le disque a pris ces gestes : l'histoire sait qui a écrit quoi.
fn au_disque(s: &mut Store) {
    for (k, e) in s.journal.prendre_les_ecrits_signes().iter().enumerate() {
        suivre_l_ecriture(
            &mut s.journal.provenances,
            &e.transaction,
            None,
            k as i64 + 1,
        );
    }
}

/// Le vrai nom du texte qui dit ces mots.
fn qui_dit(s: &Store, mots: &str) -> Option<String> {
    let notes = &s.project.boards[0].annotations;
    let note = notes
        .iter()
        .find(|a| a.own_text().as_deref() == Some(mots))?;
    Some(note.id().to_string())
}

fn retirer(s: &mut Store, mots: &str) {
    let nom = qui_dit(s, mots).expect("il est là");
    s.remove_annotations(T, &[&nom]);
}

/// Les deux textes sont là, sous deux noms.
fn deux_textes(s: &Store, quoi: &str) {
    let (ancien, neuf) = (qui_dit(s, "ancien"), qui_dit(s, "neuf"));
    assert!(ancien.is_some(), "{quoi} : l'ancien est revenu");
    assert!(neuf.is_some(), "{quoi} : le neuf est resté");
    assert_ne!(ancien, neuf, "{quoi} : deux noms");
}

/// **Le numéro d'un texte retiré ne revient pas**, que le disque ait déjà pris ces gestes ou non.
#[test]
fn noms_549_le_numero_d_un_texte_retire_ne_se_redonne_pas() {
    for sur_le_disque in [false, true] {
        let mut s = Store::new("x");
        s.load_project(depart());
        let ancien = elle_pose(&mut s, None, "ancien");
        retirer(&mut s, "ancien");
        if sur_le_disque {
            au_disque(&mut s);
        }
        let neuf = elle_pose(&mut s, None, "neuf");
        assert_ne!(ancien, neuf, "sur le disque : {sur_le_disque}");
    }
}

/// **À deux** : Bob retire l'ancien, l'IA pose par le Glucose d'Alice, Bob défait son retrait. Sous un nom qu'elle choisit aussi.
#[test]
fn noms_549_a_deux_defaire_le_retrait_garde_les_deux_textes() {
    for nom in [None, Some("rapport")] {
        let (mut salle, mut alice, mut bob): (Salle, Store, Store) = depart_de(depart());
        elle_pose(&mut alice, nom, "ancien");
        salle.poster(&mut alice);
        tous(&salle, [&mut alice, &mut bob]);
        retirer(&mut bob, "ancien");
        salle.poster(&mut bob);
        tous(&salle, [&mut alice, &mut bob]);
        elle_pose(&mut alice, nom, "neuf");
        salle.poster(&mut alice);
        tous(&salle, [&mut alice, &mut bob]);
        assert!(bob.undo(), "Bob défait son retrait");
        salle.poster(&mut bob);
        tous(&salle, [&mut alice, &mut bob]);
        deux_textes(&alice, &format!("chez Alice, {nom:?}"));
        deux_textes(&bob, &format!("chez Bob, {nom:?}"));
    }
}

/// **À la réouverture**, le compteur repart de ce que l'histoire connaît, pas du plus grand nom encore là.
#[test]
fn noms_549_rouvert_le_document_ne_redonne_pas_un_nom_retire() {
    let mut s = Store::new("x");
    s.load_project(depart());
    let id = s.generate_id("text");
    s.add_annotation(T, Annotation::text(&id, 0.0, 0.0, "ancien"));
    retirer(&mut s, "ancien");
    au_disque(&mut s);
    let mut rouvert = Store::new("x");
    rouvert.load_project(s.project.clone());
    rouvert.journal.provenances = s.journal.provenances.clone();
    rouvert.retenir_les_noms_donnes();
    assert_ne!(rouvert.generate_id("text"), id);
}

/// **Seul** : défaire deux fois, puis refaire, passe par chaque état sans mêler les deux textes.
#[test]
fn noms_549_seul_ctrl_z_retrouve_chaque_texte() {
    let mut s = Store::new("x");
    s.load_project(depart());
    elle_pose(&mut s, None, "ancien");
    retirer(&mut s, "ancien");
    elle_pose(&mut s, None, "neuf");
    assert!(s.undo());
    assert_eq!((qui_dit(&s, "ancien"), qui_dit(&s, "neuf")), (None, None));
    assert!(s.undo());
    assert!(qui_dit(&s, "ancien").is_some());
    assert!(s.redo() && s.redo());
    assert!(qui_dit(&s, "neuf").is_some());
    assert_eq!(qui_dit(&s, "ancien"), None);
}
