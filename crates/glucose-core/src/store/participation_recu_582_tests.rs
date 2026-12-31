//! 🐞 582 — **Ce que la salle a apporté n'est pas à moi.** Bob a reçu des gestes d'Alice, et son fichier les porte ; Glucose est tué
//! avant d'avoir noté qu'il les avait. À son retour, le passé commun est plus vieux que son document : ce qu'il a reçu passait pour
//! écrit de sa main.

use super::absence::revenir_des_deux_facons;
use super::partager_tests::echanger;
use super::retour_tests::ferme;
use super::tests::{depart, Salle};
use super::*;
use crate::store::journal::par_propriete::Lecture;
use crate::store::revenir::{CeQueLaSalleGarde, Revenu};
use crate::types::{Annotation, BoardImage};

const T: &str = "main";

type Geste = fn(&mut Store);

/// Les deux partent d'un texte et d'une photo ; `recu` arrive chez Bob, `loin` est de sa main, et `depuis` se fait sans lui.
fn tue_trop_tot(recu: Geste, loin: Geste, depuis: Geste) -> (Revenu, Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_annotation(T, Annotation::text("etat", 0.0, 300.0, "14 h"));
    alice.add_image(T, BoardImage::new("photo", 600.0, 0.0, 120.0, 90.0));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let note = salle.lettres.len() as u64;
    recu(&mut alice);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let mut bob = ferme(&bob);
    loin(&mut bob);
    depuis(&mut alice);
    salle.poster(&mut alice);
    let revenu =
        revenir_des_deux_facons(&salle, &mut bob, Some((note, Lecture::ParChamp)), "b9").unwrap();
    (revenu, salle, alice, bob)
}

/// Bob n'a rien fait : rien ne se pose à côté, rien ne se dit, rien ne part, et il voit ce que voit Alice.
fn rien_de_bob(quoi: &str, recu: Geste, depuis: Geste) {
    let (revenu, mut salle, mut alice, mut bob) = tue_trop_tot(recu, |_| (), depuis);
    assert_eq!(revenu.a_cote, Vec::<String>::new(), "{quoi} : à côté");
    assert_eq!(revenu.conflits, Vec::<String>::new(), "{quoi} : conflits");
    assert_eq!(revenu.croises, [], "{quoi} : croisés");
    let avant = salle.lettres.len();
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(salle.lettres.len(), avant, "{quoi} : une lettre de Bob");
    let dit = |s: &Store| format!("{:?}", s.project.boards);
    assert_eq!(dit(&bob), dit(&alice), "{quoi}");
}

fn dire(s: &mut Store, mots: &str) {
    s.ecrire_le_texte(T, "etat", mots);
}

fn poser(s: &mut Store) {
    s.add_annotation(T, Annotation::text("neuf", 0.0, 900.0, "tout neuf"));
}

/// **Le texte qu'il a reçu, puis qu'elle a récrit sans lui**, n'a pas de copie : c'est la scène de son téléphone.
#[test]
fn recu_582_un_texte_venu_de_la_salle_ne_se_pose_jamais_a_cote() {
    rien_de_bob("récrit", |a| dire(a, "15 h"), |a| dire(a, "16 h"));
    let (deux, trois): (Geste, Geste) = (
        |a| {
            dire(a, "15 h");
            dire(a, "15 h 12");
        },
        |a| {
            dire(a, "16 h");
            dire(a, "14 h");
        },
    );
    rien_de_bob("récrit deux fois, puis revenu au premier", deux, trois);
    let bouge: Geste = |a| {
        dire(a, "15 h");
        a.select_annotation("etat".into(), false);
        a.move_selected(T, 40.0, 0.0);
    };
    let (revenu, _, alice, bob) = tue_trop_tot(bouge, |_| (), |a| dire(a, "16 h"));
    assert!(revenu.a_cote.is_empty(), "récrit et déplacé");
    assert_eq!(bob.project.boards, alice.project.boards);
}

/// **Ce qu'il a reçu, puis qu'elle a retiré**, ne revient pas ; ce qu'elle avait retiré, puis rendu, ne repart pas.
#[test]
fn recu_582_ce_que_la_salle_retire_ou_rend_apres_le_reste() {
    rien_de_bob("posé, puis retiré", poser, |a| {
        a.remove_annotations(T, &["neuf"]);
    });
    rien_de_bob(
        "une photo posée, puis retirée",
        |a| {
            a.add_image(T, BoardImage::new("autre", 900.0, 0.0, 120.0, 90.0));
        },
        |a| {
            a.remove_images(T, &["autre"]);
        },
    );
    rien_de_bob("posé, puis récrit", poser, |a| {
        a.ecrire_le_texte(T, "neuf", "récrit");
    });
    let retirer: Geste = |a| {
        a.remove_annotations(T, &["etat"]);
    };
    rien_de_bob("retiré, puis rendu", retirer, |a| {
        a.undo();
    });
    let onglet: Geste = |a| {
        let id = a.add_board("un onglet");
        a.add_annotation(&id, Annotation::text("dedans", 0.0, 0.0, "dedans"));
    };
    rien_de_bob("un onglet posé, puis récrit dedans", onglet, |a| {
        let id = a.project.boards.last().unwrap().id.clone();
        a.ecrire_le_texte(&id, "dedans", "récrit");
    });
    rien_de_bob("un onglet posé, puis retiré", onglet, |a| {
        let id = a.project.boards.last().unwrap().id.clone();
        a.try_remove_board(&id).unwrap();
    });
}

/// **Ce que Bob a écrit de sa main par-dessus ne se perd pas** : la salle l'emporte, ses mots se posent à côté.
#[test]
fn recu_582_mes_mots_par_dessus_se_gardent() {
    let (revenu, _, _, bob) = tue_trop_tot(
        |a| dire(a, "15 h"),
        |b| dire(b, "de ma main"),
        |a| dire(a, "16 h"),
    );
    assert_eq!(revenu.a_cote, ["etat"]);
    let mots: Vec<_> = (bob.project.boards[0].annotations.iter())
        .filter_map(Annotation::own_text)
        .collect();
    assert!(
        ["16 h", "de ma main"]
            .iter()
            .all(|m| mots.iter().any(|n| n == m)),
        "{mots:?}"
    );
}

/// **Récrit par lui, puis retiré par elle** : ses mots font revenir le bloc, comme en direct.
#[test]
fn recu_582_mes_mots_dans_ce_qu_elle_retire_reviennent() {
    let (_, _, _, bob) = tue_trop_tot(
        poser,
        |b| {
            b.ecrire_le_texte(T, "neuf", "de ma main");
        },
        |a| {
            a.remove_annotations(T, &["neuf"]);
        },
    );
    let garde = (bob.project.boards[0].annotations.iter())
        .any(|n| n.own_text().as_deref() == Some("de ma main"));
    assert!(garde);
}

/// **Posé par elle, récrit par lui, puis par elle sans lui** : il n'a pas lu ses derniers mots, il ne les efface donc pas. Les deux
/// textes restent.
#[test]
fn recu_582_les_mots_que_je_n_ai_pas_lus_restent() {
    let (_, _, _, bob) = tue_trop_tot(
        poser,
        |b| {
            b.ecrire_le_texte(T, "neuf", "de ma main");
        },
        |a| {
            a.ecrire_le_texte(T, "neuf", "récrit sans lui");
        },
    );
    let mots: Vec<_> = (bob.project.boards[0].annotations.iter())
        .filter_map(Annotation::own_text)
        .collect();
    for m in ["de ma main", "récrit sans lui"] {
        assert!(mots.iter().any(|n| n == m), "{m} : {mots:?}");
    }
}

fn glisser(s: &mut Store, photo: &str, de: f64) {
    s.select_image(photo.into(), false);
    s.glisser_la_selection(T, (de, 0.0));
}

/// **Une place reçue, que son fichier porte à coup sûr, n'est pas à lui** : glissée puis remise par elle, la photo reste où elle l'a
/// remise. Un déplacement ne se lit pas dans les lettres : seul le fichier dit qu'il était déjà là.
#[test]
fn recu_582_une_place_que_le_fichier_a_deja_ne_repart_pas() {
    let (mut salle, mut alice, mut bob) = depart();
    alice.add_image(T, BoardImage::new("photo", 600.0, 0.0, 120.0, 90.0));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let note = salle.lettres.len() as u64;
    glisser(&mut alice, "photo", 40.0);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let deja: Vec<u64> = (note + 1..=salle.lettres.len() as u64).collect();
    assert!(!deja.is_empty());
    let mut bob = ferme(&bob);
    glisser(&mut alice, "photo", -40.0);
    salle.poster(&mut alice);
    let Envoi::Base(base) = &salle.lettres[0].1.envoi else {
        panic!("la base d'abord");
    };
    let geste = |(n, s): &(u64, Sortant)| match &s.envoi {
        Envoi::Geste(g) => Some((*n, g.clone())),
        _ => None,
    };
    let gestes: Vec<_> = salle.lettres.iter().filter_map(geste).collect();
    let garde = CeQueLaSalleGarde {
        base,
        gestes: &gestes,
        n: salle.lettres.len() as u64,
        manquees: &[],
        deja: &deja,
        miennes: &[],
    };
    let retenu = Some((note, Lecture::ParChamp));
    let revenu = bob.revenir_dans_la_salle(garde, retenu, "b9", true);
    assert_eq!(revenu.unwrap().croises, []);
    let ou = |s: &Store| s.project.boards[0].image("photo").unwrap().x;
    assert_eq!((ou(&alice), ou(&bob)), (600.0, 600.0));
    let avant = salle.lettres.len();
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(salle.lettres.len(), avant, "une lettre de Bob");
}
