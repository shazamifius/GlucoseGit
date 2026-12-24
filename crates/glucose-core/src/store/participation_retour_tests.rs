//! **Fermer Glucose, travailler loin de la salle, revenir** : tout ce qui s'est écrit là y entre, et rien d'autre.

use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::hasard::Hasard;
use crate::store::journal::partage::EditionPartagee;
use crate::store::journal::{Edit, Slot};
use crate::store::revenir::{CeQueLaSalleGarde, Revenu};
use crate::types::{Annotation, Viewport};
use std::collections::BTreeMap;

/// Ce document, rouvert ailleurs qu'en mémoire : le partage s'est arrêté, le fichier est resté.
pub(super) fn ferme(s: &Store) -> Store {
    let mut loin = Store::new("x");
    loin.load_project(s.project.clone());
    loin.proprietaire.clone_from(&s.proprietaire);
    loin.appareil.clone_from(&s.appareil);
    loin.rideaux_retires.clone_from(&s.rideaux_retires);
    loin
}

/// **Revient dans la salle**, comme au lancement : `vu`, le dernier numéro que le fichier contient. Rend ce qui s'est
/// rencontré.
pub(super) fn rentrer(salle: &Salle, s: &mut Store, vu: usize, marque: &str) -> Vec<String> {
    let revenu = revenir(salle, s, vu, marque);
    assert_eq!(revenu.gardes, 0, "une édition du retour a été refusée");
    revenu.conflits
}

/// Le même retour, et tout ce qu'il a fait.
pub(super) fn revenir(salle: &Salle, s: &mut Store, vu: usize, marque: &str) -> Revenu {
    revenir_de(salle, s, Some(vu as u64), marque)
}

/// Cette salle n'est pas celle qu'il a connue : aucun passé commun.
pub(super) fn revenir_sans_passe(salle: &Salle, s: &mut Store, marque: &str) {
    revenir_de(salle, s, None, marque);
}

fn revenir_de(salle: &Salle, s: &mut Store, vu: Option<u64>, marque: &str) -> Revenu {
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
    let revenu = s.revenir_dans_la_salle(garde, vu.map(|vu| (vu, lecture)), marque, true);
    s.relier_a_la_salle(true);
    revenu.unwrap()
}

/// **Rouvrir Glucose quand rien n'a changé n'écrit rien** : ni dans l'histoire du document, ni vers la salle, et aucun tableau
/// n'est repris.
fn rouvrir_n_ecrit_rien(salle: &Salle, s: &Store, comment: &str) {
    let mut s = ferme(s);
    let avant = s.project.clone();
    let revenu = revenir(salle, &mut s, salle.lettres.len(), "z9");
    assert_eq!(revenu.pris_entiers, 0, "{comment} : un tableau repris");
    let ecrits = s.journal.prendre_les_ecrits();
    assert!(ecrits.is_empty(), "{comment} : l'histoire s'allonge");
    s.partager_les_gestes();
    let partent = s.prendre_les_sortants();
    assert!(partent.is_empty(), "{comment} : une lettre part");
    assert_eq!(s.project, avant, "{comment}");
}

/// D'où Bob regarde ce tableau, et ses signets, ailleurs que ceux de la salle.
fn regarder_ailleurs(bob: &mut Store, tableau: &str) -> (Viewport, Viewport) {
    let vue = Viewport {
        x: -340.0,
        y: 1250.0,
        scale: 0.31,
    };
    let signet = Viewport { x: 7.0, ..vue };
    bob.set_viewport(tableau, vue);
    bob.set_bookmark(tableau, "1", signet);
    (vue, signet)
}

/// **Où je regarde et mes signets restent les miens au retour**, que rien n'ait changé, ou que la salle impose son ordre et
/// que le tableau soit pris entier ; et la fois d'après n'écrit rien.
#[test]
fn retour_266_ma_vue_et_mes_signets_restent_les_miens() {
    for passe_devant in [false, true] {
        let (mut salle, mut alice, mut bob) = depart();
        let main = alice.project.boards[0].id.clone();
        for id in ["a", "b", "c"] {
            alice.add_annotation(&main, Annotation::text(id, 0.0, 0.0, id));
        }
        salle.poster(&mut alice);
        salle.livrer(&mut alice);
        salle.livrer(&mut bob);
        let vu = salle.lettres.len();
        let mut bob = ferme(&bob);
        let (vue, signet) = regarder_ailleurs(&mut bob, &main);
        if passe_devant {
            bob.set_selected_annotation_ids(vec!["a".into()]);
            assert_eq!(
                bob.move_selection_in_stack(&main, crate::store::StackMove::Front),
                1
            );
        }
        let revenu = revenir(&salle, &mut bob, vu, "k9");
        assert_eq!(revenu.pris_entiers, usize::from(passe_devant));
        assert_eq!(bob.viewport(), vue);
        assert_eq!(bob.bookmark(&main, "1"), Some(signet));
        salle.poster(&mut bob);
        salle.livrer(&mut bob);
        salle.livrer(&mut alice);
        assert_eq!(ordre(&bob), ordre(&alice));
        assert_ne!(alice.viewport(), vue, "Alice regarde ailleurs");
        rouvrir_n_ecrit_rien(&salle, &bob, &format!("passé devant : {passe_devant}"));
    }
}

/// Les notes du premier tableau, par leur nom : leur ordre n'est pas comparé.
fn notes(s: &Store) -> BTreeMap<String, String> {
    let notes = s.project.boards[0].annotations.iter();
    notes
        .map(|a| (a.id().to_string(), format!("{a:?}")))
        .collect()
}

/// Les notes du premier tableau, de la plus au fond à la plus devant.
fn ordre(s: &Store) -> Vec<String> {
    (s.project.boards[0].annotations.iter())
        .map(|a| a.id().to_string())
        .collect()
}

/// **Le singe du retour** : Alice et Bob posent, glissent, retirent, mettent devant, la salle livre quand elle veut ; Bob ferme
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
        let (vue, signet) = regarder_ailleurs(&mut bob, &main);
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
        assert_eq!(ordre(&alice), ordre(&bob), "graine {graine}");
        assert_eq!(bob.viewport(), vue, "graine {graine}");
        assert_eq!(bob.bookmark(&main, "1"), Some(signet), "graine {graine}");
        rouvrir_n_ecrit_rien(&salle, &bob, &format!("graine {graine}"));
    }
}

/// Pose une note, en glisse une, ou en retire une.
fn un_geste(s: &mut Store, tableau: &str, id: &str, h: &mut Hasard) {
    let la: Vec<String> = notes(s).into_keys().collect();
    match (h.sous(6), la.get(h.sous(la.len().max(1)))) {
        (0, Some(un)) => {
            s.remove_annotations(tableau, &[un.as_str()]);
        }
        (1, Some(un)) => {
            s.set_selected_annotation_ids(vec![un.clone()]);
            s.move_selected(tableau, 10.0, 5.0);
        }
        (2, Some(un)) => {
            s.set_selected_annotation_ids(vec![un.clone()]);
            s.move_selection_in_stack(tableau, crate::store::StackMove::Front);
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

/// **Loin de la salle, une note passe devant une autre** : l'ordre n'est plus le même ici et là-bas, et ce que Bob a écrit
/// revient quand même, tout entier — la note qu'il pose, celle qu'il glisse.
#[test]
fn retour_259_une_note_passee_devant_ne_fait_rien_perdre() {
    let (mut salle, mut alice, mut bob) = depart();
    let main = alice.project.boards[0].id.clone();
    bob.add_annotation(&main, Annotation::text("fond", 0.0, 0.0, "fond"));
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    // Chacun pose la sienne sans avoir reçu l'autre : la salle met celle d'Alice d'abord.
    bob.add_annotation(&main, Annotation::text("de-bob", 0.0, 0.0, "x"));
    bob.ecrits_a_consigner();
    alice.add_annotation(&main, Annotation::text("d-alice", 0.0, 0.0, "x"));
    salle.poster(&mut alice);
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    let vu = salle.lettres.len();
    let mut bob = ferme(&bob);
    bob.set_selected_annotation_ids(vec!["de-bob".into()]);
    bob.move_selection_in_stack(&main, crate::store::StackMove::Front);
    bob.add_annotation(
        &main,
        Annotation::text("au-loin", 9.0, 9.0, "deux heures de travail"),
    );
    bob.set_selected_annotation_ids(vec!["de-bob".into()]);
    bob.move_selected(&main, 40.0, 0.0);
    rentrer(&salle, &mut bob, vu, "k9");
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    assert!(
        ordre(&bob).contains(&"au-loin".to_string()),
        "{:?}",
        ordre(&bob)
    );
    assert_eq!(notes(&bob), notes(&alice));
    assert_eq!(ordre(&bob), ordre(&alice), "la même note devant");
}

/// Alice et Bob dans la salle ; une membrane « m », où vit le rideau personnel d'Alice.
fn avec_un_rideau_personnel() -> (Salle, Store, Store, String) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.proprietaire = Some("Alice".into());
    bob.proprietaire = Some("Bob".into());
    let main = alice.project.boards[0].id.clone();
    alice.add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let elle = CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    };
    let t = alice.creer_un_rideau("m", elle, 1).unwrap();
    alice.add_annotation(&t, Annotation::text("secret", 0.0, 0.0, "secret"));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    (salle, alice, bob, t)
}

/// **Bob retire la membrane où vit le rideau personnel d'Alice**, qu'il ne voit pas : elle revient chez elle avec lui, en
/// ligne comme à son retour ; le rideau ne devient pas un onglet, et ne part jamais.
#[test]
fn porte_260_retirer_une_membrane_ne_montre_pas_le_rideau_personnel_qui_y_vit() {
    for au_loin in [false, true] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_personnel();
        let main = alice.project.boards[0].id.clone();
        let vu = salle.lettres.len();
        if au_loin {
            alice = ferme(&alice);
        }
        bob.remove_annotations(&main, &["m"]);
        salle.poster(&mut bob);
        if au_loin {
            rentrer(&salle, &mut alice, vu, "a4");
        }
        salle.livrer(&mut alice);
        alice.add_annotation(&t, Annotation::text("encore", 0.0, 0.0, "encore"));
        salle.poster(&mut alice);
        let mut alice = ferme(&alice);
        rentrer(&salle, &mut alice, salle.lettres.len(), "a5");
        salle.poster(&mut alice);
        salle.livrer(&mut bob);
        let parti = format!("{:?}", salle.lettres);
        assert!(
            !parti.contains("secret") && !parti.contains("encore"),
            "il part ({au_loin})"
        );
        assert_eq!(bob.onglets().count(), 1);
        assert_eq!(
            alice.onglets().count(),
            1,
            "il devient un onglet ({au_loin})"
        );
        let (_, porte) = alice.membrane_du_rideau(&t).expect("sa porte");
        assert_eq!(alice.rideaux_montrables(porte).len(), 1);
        assert_eq!(ordre(&alice), ordre(&bob), "une seule membrane");
    }
}

/// **Bob a une version d'avant** : il ne sait rien des portes, et n'en a pas. La membrane revient une fois par retrait, sans
/// aller-retour, et rien de ce qu'il reçoit ne dit qu'un rideau personnel y vit.
#[test]
fn porte_260_une_version_d_avant_retire_la_membrane_elle_revient_une_fois() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_personnel();
    let main = alice.project.boards[0].id.clone();
    for retrait in 1..=2 {
        bob.remove_annotations(&main, &["m"]);
        salle.poster(&mut bob);
        let avant = salle.lettres.len();
        for _ in 0..4 {
            salle.livrer(&mut alice);
            salle.poster(&mut alice);
            salle.livrer(&mut bob);
            salle.poster(&mut bob);
        }
        assert_eq!(salle.lettres.len(), avant + 1, "une seule lettre la rend");
        assert_eq!(
            alice.partage.as_ref().unwrap().portes_reposees.len(),
            retrait
        );
        assert_eq!(notes(&bob).len(), 1);
        assert!(bob.rideaux_de("m").is_empty(), "Bob voit le rideau");
        let chez_bob = format!("{:?}", bob.project);
        assert!(!chez_bob.contains(&t) && !chez_bob.contains("Alice"));
        assert_eq!(alice.membrane_du_rideau(&t), Some((main.as_str(), "m")));
    }
}

/// **Bob défait son retrait pendant que la membrane revient** : elle n'est pas en double, et le rideau y est encore.
#[test]
fn porte_260_ctrl_z_du_retrait_ne_prend_pas_le_rideau() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_personnel();
    let main = alice.project.boards[0].id.clone();
    bob.remove_annotations(&main, &["m"]);
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    assert_eq!(alice.partage.as_ref().unwrap().portes_reposees.len(), 1);
    assert!(bob.undo());
    salle.poster(&mut alice);
    salle.poster(&mut bob);
    for _ in 0..2 {
        salle.livrer(&mut alice);
        salle.livrer(&mut bob);
        salle.poster(&mut alice);
    }
    assert_eq!(alice.membrane_du_rideau(&t), Some((main.as_str(), "m")));
    assert_eq!(alice.rideaux_montrables("m").len(), 1);
    assert_eq!(ordre(&alice), ordre(&bob));
}

/// **Retirée puis rendue avant qu'Alice ne reçoive rien** : ses rideaux retrouvent leur membrane, sans en faire une seconde.
#[test]
fn porte_260_retiree_puis_rendue_d_un_coup_elle_reste_seule() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_personnel();
    let main = alice.project.boards[0].id.clone();
    let vu = salle.lettres.len();
    bob.remove_annotations(&main, &["m"]);
    salle.poster(&mut bob);
    assert!(bob.undo());
    salle.poster(&mut bob);
    assert_eq!(
        salle.lettres.len(),
        vu + 2,
        "le retrait et son retour partent"
    );
    salle.livrer(&mut alice);
    assert_eq!(alice.membrane_du_rideau(&t), Some((main.as_str(), "m")));
    assert_eq!(ordre(&alice), ["m"]);
    assert_eq!(alice.onglets().count(), 1);
}

/// **Bob retire le dossier qui contenait la membrane** : elle revient sur le premier tableau.
#[test]
fn porte_260_le_dossier_retire_la_membrane_revient_ailleurs() {
    let (mut salle, mut alice, mut bob, _) = avec_un_rideau_personnel();
    let main = alice.project.boards[0].id.clone();
    alice.create_folder(&main, crate::types::CanvasFolder::new("f", "Dossier", ""));
    let dedans = alice.project.boards.last().unwrap().id.clone();
    alice.add_annotation(&dedans, Annotation::membrane("m2", 0.0, 0.0, 400.0, 300.0));
    let elle = alice.rideaux_de("m")[0].clone();
    let elle = CurtainOwner {
        id: elle.owner_id,
        name: elle.owner_name,
        color: elle.owner_color,
    };
    let t = alice.creer_un_rideau("m2", elle, 2).unwrap();
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    bob.remove_folders(&main, &["f"]);
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    assert!(alice.project.boards.iter().all(|b| b.id != dedans));
    assert_eq!(alice.membrane_du_rideau(&t), Some((main.as_str(), "m2")));
    assert_eq!(alice.onglets().count(), 1);
}

/// **Bob supprime l'onglet où vivent les rideaux d'Alice**, le premier : leurs membranes reviennent sur l'onglet qui reste,
/// jamais dans un rideau, qui n'aurait plus d'entrée et que le prochain ménage emporterait. En ligne comme au retour.
#[test]
fn porte_314_l_onglet_supprime_la_membrane_revient_sur_un_onglet() {
    for au_loin in [false, true] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_personnel();
        let main = alice.project.boards[0].id.clone();
        alice.add_annotation(&main, Annotation::membrane("m2", 0.0, 0.0, 400.0, 300.0));
        let elle = alice.rideaux_de("m")[0].clone();
        let elle = CurtainOwner {
            id: elle.owner_id,
            name: elle.owner_name,
            color: elle.owner_color,
        };
        let second = alice.creer_un_rideau("m2", elle, 2).unwrap();
        let reste = alice.add_board("B");
        salle.poster(&mut alice);
        salle.livrer(&mut alice);
        salle.livrer(&mut bob);
        let vu = salle.lettres.len();
        assert!(bob.try_remove_board(&main).is_ok());
        salle.poster(&mut bob);
        if au_loin {
            revenir(&salle, &mut alice, vu, "a9");
        } else {
            salle.livrer(&mut alice);
        }
        for (rideau, m) in [(&t, "m"), (&second, "m2")] {
            let porte = alice.membrane_du_rideau(rideau);
            assert_eq!(porte, Some((reste.as_str(), m)), "au loin : {au_loin}");
        }
        assert_eq!(alice.onglets().count(), 1);
        // Loin des membranes : un dossier prend ce qu'il recouvre.
        let mut loin_d_elles = crate::types::CanvasFolder::new("f", "Dossier", "");
        loin_d_elles.x = 5000.0;
        alice.create_folder(&reste, loin_d_elles);
        alice.remove_folders(&reste, &["f"]);
        for rideau in [&t, &second] {
            assert!(alice.board(rideau).is_some(), "le ménage l'emporte");
        }
    }
}

/// **Chacun supprime l'onglet que l'autre garde** : il n'en reste aucun. La membrane d'Alice revient sur un onglet neuf, le
/// même chez les deux, et le rideau ne part pas.
#[test]
fn porte_314_sans_aucun_onglet_la_membrane_en_rend_un() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_personnel();
    let main = alice.project.boards[0].id.clone();
    let autre = alice.add_board("B");
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    assert!(alice.try_remove_board(&autre).is_ok());
    assert!(bob.try_remove_board(&main).is_ok());
    for _ in 0..3 {
        salle.poster(&mut alice);
        salle.poster(&mut bob);
        salle.livrer(&mut alice);
        salle.livrer(&mut bob);
    }
    let onglets = |s: &Store| {
        s.onglets()
            .map(|(id, ..)| id.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(onglets(&alice).len(), 1);
    assert_eq!(onglets(&alice), onglets(&bob));
    let porte = alice.membrane_du_rideau(&t).map(|(b, _)| b.to_string());
    assert_eq!(porte, Some(onglets(&alice).remove(0)));
    assert!(!format!("{:?}", bob.project).contains("secret"));
}

/// **Un document déjà touché** : son rideau enfermé en lui-même retrouve une entrée à l'ouverture, avec ses mots ; un document
/// sain ne bouge pas.
#[test]
fn porte_314_un_rideau_enferme_se_raccroche_a_l_ouverture() {
    let (_, alice, _, t) = avec_un_rideau_personnel();
    let main = alice.project.boards[0].id.clone();
    let mut enferme = alice.project.clone();
    let porte = enferme.boards[0].annotations.remove(0);
    let la = |p: &Project| p.boards.iter().position(|b| b.id == t).unwrap();
    let rang = la(&enferme);
    enferme.boards[rang].annotations.push(porte);
    let mut rouvert = Store::new("x");
    rouvert.load_project(enferme.clone());
    assert_eq!(rouvert.membrane_du_rideau(&t), Some((main.as_str(), "m")));
    assert_eq!(rouvert.board(&t).unwrap().annotations.len(), 1, "ses mots");
    // Son onglet n'est plus là non plus : il en a un neuf.
    enferme.boards.retain(|b| b.id == t);
    rouvert.load_project(enferme);
    assert_eq!(rouvert.onglets().count(), 1);
    assert!(rouvert.board(&rouvert.project.active_board_id).is_some());
    let porte = rouvert.membrane_du_rideau(&t).map(|(b, _)| b.to_string());
    assert_eq!(
        porte,
        rouvert.onglets().next().map(|(id, ..)| id.to_string())
    );
    let mut sain = Store::new("x");
    sain.load_project(alice.project.clone());
    assert_eq!(sain.project.boards, alice.project.boards);
}

/// **Deux rideaux nés sans réseau peuvent porter le même numéro.** Bob retire la membrane, la rend, puis la retire encore
/// avec son rideau à lui ; Alice, revenue, reçoit tout d'un coup : le sien reste, avec ses mots.
#[test]
fn porte_260_retiree_deux_fois_avec_un_homonyme_elle_garde_le_rideau() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_personnel();
    let main = alice.project.boards[0].id.clone();
    bob.remove_annotations(&main, &["m"]);
    salle.poster(&mut bob);
    assert!(bob.undo());
    salle.poster(&mut bob);
    bob.remove_annotations(&main, &["m"]);
    salle.poster(&mut bob);
    let homonyme = Edit::Board {
        slot: Slot::removed(1, crate::types::Board::new(t.clone(), "")),
    };
    let geste = GestePartage {
        editions: vec![EditionPartagee::Telle(homonyme)],
    };
    let lettre = Sortant {
        id: "k3-99".into(),
        main: Main::Humain,
        envoi: Envoi::Geste(geste),
    };
    salle.lettres.push((salle.lettres.len() as u64 + 1, lettre));
    salle.livrer(&mut alice);
    assert_eq!(alice.membrane_du_rideau(&t), Some((main.as_str(), "m")));
    let b = alice.project.boards.iter().find(|b| b.id == t).unwrap();
    assert!(b.annotation("secret").is_some(), "son mot est là");
    assert_eq!(alice.onglets().count(), 1);
}

/// **Bob supprime l'onglet où vivent les rideaux d'Alice**, le premier : leurs membranes reviennent sur l'onglet qui reste,
/// jamais dans un rideau, qui n'aurait plus d'entrée et que le prochain ménage emporterait. En ligne comme au retour.
#[test]
fn porte_314_l_onglet_supprime_la_membrane_revient_sur_un_onglet() {
    for au_loin in [false, true] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_personnel();
        let main = alice.project.boards[0].id.clone();
        alice.add_annotation(&main, Annotation::membrane("m2", 0.0, 0.0, 400.0, 300.0));
        let elle = alice.rideaux_de("m")[0].clone();
        let elle = CurtainOwner {
            id: elle.owner_id,
            name: elle.owner_name,
            color: elle.owner_color,
        };
        let second = alice.creer_un_rideau("m2", elle, 2).unwrap();
        let reste = alice.add_board("B");
        salle.poster(&mut alice);
        salle.livrer(&mut alice);
        salle.livrer(&mut bob);
        let vu = salle.lettres.len();
        assert!(bob.try_remove_board(&main).is_ok());
        salle.poster(&mut bob);
        if au_loin {
            revenir(&salle, &mut alice, vu, "a9");
        } else {
            salle.livrer(&mut alice);
        }
        for (rideau, m) in [(&t, "m"), (&second, "m2")] {
            let porte = alice.membrane_du_rideau(rideau);
            assert_eq!(porte, Some((reste.as_str(), m)), "au loin : {au_loin}");
        }
        assert_eq!(alice.onglets().count(), 1);
        // Loin des membranes : un dossier prend ce qu'il recouvre.
        let mut loin_d_elles = crate::types::CanvasFolder::new("f", "Dossier", "");
        loin_d_elles.x = 5000.0;
        alice.create_folder(&reste, loin_d_elles);
        alice.remove_folders(&reste, &["f"]);
        for rideau in [&t, &second] {
            assert!(alice.board(rideau).is_some(), "le ménage l'emporte");
        }
    }
}

/// **Chacun supprime l'onglet que l'autre garde** : il n'en reste aucun. La membrane d'Alice revient sur un onglet neuf, le
/// même chez les deux, et le rideau ne part pas.
#[test]
fn porte_314_sans_aucun_onglet_la_membrane_en_rend_un() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_personnel();
    let main = alice.project.boards[0].id.clone();
    let autre = alice.add_board("B");
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    assert!(alice.try_remove_board(&autre).is_ok());
    assert!(bob.try_remove_board(&main).is_ok());
    for _ in 0..3 {
        salle.poster(&mut alice);
        salle.poster(&mut bob);
        salle.livrer(&mut alice);
        salle.livrer(&mut bob);
    }
    let onglets = |s: &Store| {
        s.onglets()
            .map(|(id, ..)| id.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(onglets(&alice).len(), 1);
    assert_eq!(onglets(&alice), onglets(&bob));
    let porte = alice.membrane_du_rideau(&t).map(|(b, _)| b.to_string());
    assert_eq!(porte, Some(onglets(&alice).remove(0)));
    assert!(!format!("{:?}", bob.project).contains("secret"));
}

/// **Un document déjà touché** : son rideau enfermé en lui-même retrouve une entrée à l'ouverture, avec ses mots ; un document
/// sain ne bouge pas.
#[test]
fn porte_314_un_rideau_enferme_se_raccroche_a_l_ouverture() {
    let (_, alice, _, t) = avec_un_rideau_personnel();
    let main = alice.project.boards[0].id.clone();
    let mut enferme = alice.project.clone();
    let porte = enferme.boards[0].annotations.remove(0);
    let la = |p: &Project| p.boards.iter().position(|b| b.id == t).unwrap();
    let rang = la(&enferme);
    enferme.boards[rang].annotations.push(porte);
    let mut rouvert = Store::new("x");
    rouvert.load_project(enferme.clone());
    assert_eq!(rouvert.membrane_du_rideau(&t), Some((main.as_str(), "m")));
    assert_eq!(rouvert.board(&t).unwrap().annotations.len(), 1, "ses mots");
    // Son onglet n'est plus là non plus : il en a un neuf.
    enferme.boards.retain(|b| b.id == t);
    rouvert.load_project(enferme);
    assert_eq!(rouvert.onglets().count(), 1);
    assert!(rouvert.board(&rouvert.project.active_board_id).is_some());
    let porte = rouvert.membrane_du_rideau(&t).map(|(b, _)| b.to_string());
    assert_eq!(
        porte,
        rouvert.onglets().next().map(|(id, ..)| id.to_string())
    );
    let mut sain = Store::new("x");
    sain.load_project(alice.project.clone());
    assert_eq!(sain.project.boards, alice.project.boards);
}
