//! **Fermer Glucose, travailler loin de la salle, revenir** : tout ce qui s'est écrit là y entre, et rien d'autre.

use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::hasard::Hasard;
use crate::store::revenir::CeQueLaSalleGarde;
use crate::types::Annotation;
use std::collections::BTreeMap;

/// Ce document, rouvert ailleurs qu'en mémoire : le partage s'est arrêté, le fichier est resté.
pub(super) fn ferme(s: &Store) -> Store {
    let mut loin = Store::new("x");
    loin.load_project(s.project.clone());
    loin.proprietaire.clone_from(&s.proprietaire);
    loin
}

/// **Revient dans la salle**, comme au lancement : `vu`, le dernier numéro que le fichier contient. Rend ce qui s'est
/// rencontré.
pub(super) fn rentrer(salle: &Salle, s: &mut Store, vu: usize, marque: &str) -> Vec<String> {
    let gestes: Vec<(u64, GestePartage)> = (salle.lettres[1..].iter())
        .filter_map(|(n, s)| match &s.envoi {
            Envoi::Geste(g) => Some((*n, g.clone())),
            _ => None,
        })
        .collect();
    let Envoi::Base(base) = &salle.lettres[0].1.envoi else {
        unreachable!()
    };
    let garde = CeQueLaSalleGarde {
        base,
        gestes: &gestes,
        n: salle.lettres.len() as u64,
    };
    let lecture = crate::store::journal::par_propriete::Lecture::ParChamp;
    let revenu = s.revenir_dans_la_salle(garde, Some((vu as u64, lecture)), marque, true);
    revenu.unwrap().conflits
}

/// Les notes du premier tableau, par leur nom : leur ordre n'est pas comparé.
fn notes(s: &Store) -> BTreeMap<String, String> {
    let notes = s.project.boards[0].annotations.iter();
    notes
        .map(|a| (a.id().to_string(), format!("{a:?}")))
        .collect()
}

/// **Le singe du retour** : Alice et Bob posent, glissent, retirent, la salle livre quand elle veut ; Bob ferme
/// Glucose, continue seul, et revient. **Rien de ce qu'il a fait là ne se perd**, et les deux finissent pareils.
#[test]
fn revenir_3_singe_rien_de_ce_qui_s_ecrit_loin_de_la_salle_ne_se_perd() {
    for graine in 0..2000 {
        let mut h = Hasard::de(graine);
        let (mut salle, alice, bob) = depart();
        let main = alice.project.boards[0].id.clone();
        let mut tous = [alice, bob];
        for n in 0..12 {
            let qui = h.sous(2);
            un_geste(&mut tous[qui], &main, &format!("n{qui}-{n}"), &mut h);
            if h.sous(2) == 0 {
                salle.poster(&mut tous[qui]);
            }
            let l = h.sous(2);
            salle.livrer(&mut tous[l]);
        }
        let [mut alice, mut bob] = tous;
        salle.poster(&mut bob);
        salle.livrer(&mut bob);
        let vu = salle.lettres.len();
        let mut bob = ferme(&bob);
        for n in 0..3 {
            un_geste(&mut alice, &main, &format!("a{n}"), &mut h);
        }
        salle.poster(&mut alice);
        for n in 0..3 {
            bob.add_annotation(&main, Annotation::text(format!("seul{n}"), 1.0, 0.0, "x"));
            un_geste(&mut bob, &main, &format!("b{n}"), &mut h);
        }
        let seul: Vec<String> = (notes(&bob).into_keys())
            .filter(|id| id.starts_with("seul"))
            .collect();
        rentrer(&salle, &mut bob, vu, "k9");
        for _ in 0..2 {
            salle.poster(&mut bob);
            salle.poster(&mut alice);
            salle.livrer(&mut alice);
            salle.livrer(&mut bob);
        }
        for id in seul {
            assert!(notes(&bob).contains_key(&id), "graine {graine} : {id}");
        }
        assert_eq!(notes(&alice), notes(&bob), "graine {graine}");
    }
}

/// Pose une note, en glisse une, ou en retire une.
fn un_geste(s: &mut Store, tableau: &str, id: &str, h: &mut Hasard) {
    let la: Vec<String> = notes(s).into_keys().collect();
    match (h.sous(5), la.get(h.sous(la.len().max(1)))) {
        (0, Some(un)) => {
            s.remove_annotations(tableau, &[un.as_str()]);
        }
        (1, Some(un)) => {
            s.set_selected_annotation_ids(vec![un.clone()]);
            s.move_selected(tableau, 10.0, 5.0);
        }
        _ => {
            s.add_annotation(tableau, Annotation::text(id, 0.0, 0.0, id));
        }
    }
}

/// **Né loin de la salle, un rideau personnel ne part jamais** : au retour, `Ctrl+Z` retire la membrane et son
/// rideau ensemble ; `Ctrl+Y` les rend, ce qu'il porte compris, et la vue n'a pas bougé. Seul, le tableau du rideau
/// devenait un onglet, et partait chez tous au retour suivant.
#[test]
fn revenir_3_ne_loin_de_la_salle_un_rideau_personnel_ne_part_jamais() {
    let (mut salle, alice, mut bob) = depart();
    let main = alice.project.boards[0].id.clone();
    let mut alice = ferme(&alice);
    alice.proprietaire = Some("Alice".into());
    alice.add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let elle = CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    };
    let t = alice.creer_un_rideau("m", elle, 1).unwrap();
    alice.add_annotation(&t, Annotation::text("secret", 0.0, 0.0, "secret"));
    alice.set_active_board_id(&t);
    let porte = |s: &Store| {
        let b = s.project.boards.iter().find(|b| b.id == t);
        b.map(|b| b.annotation("secret").is_some())
    };
    rentrer(&salle, &mut alice, 1, "a8");
    assert_eq!(alice.project.active_board_id, t);
    assert_eq!(porte(&alice), Some(true));
    assert!(alice.undo());
    assert_eq!((alice.onglets().count(), porte(&alice)), (1, None));
    assert!(alice.redo());
    assert_eq!(porte(&alice), Some(true));
    assert!(alice.undo());
    salle.poster(&mut alice);
    let mut alice = ferme(&alice);
    rentrer(&salle, &mut alice, salle.lettres.len(), "a9");
    salle.poster(&mut alice);
    salle.livrer(&mut bob);
    assert_eq!((bob.onglets().count(), porte(&bob)), (1, None));
}
