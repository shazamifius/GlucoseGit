//! **PARTAGE-4 relu en adversaire** : chaque scène où ce que quelqu'un a écrit dans un rideau pouvait se perdre, ou se
//! montrer à qui ne devait pas le lire.

use super::partager_tests::{
    a_qui, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, mots, nomme, ouvrir, repris,
    textes,
};
use super::retour_tests::{ferme, rentrer};
use super::tests::Salle;
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::journal::fusion_projet::fondre_le_document;
use crate::store::journal::{Edit, Slot};
use crate::store::{CeQueLaSalleGarde, Ouverture};
use crate::types::{Annotation, CanvasFolder};

pub(super) fn a_bob() -> CurtainOwner {
    CurtainOwner {
        id: "Bob".into(),
        name: "Bob".into(),
        color: "#0000ff".into(),
    }
}

pub(super) fn dit(salle: &Salle, mot: &str) -> bool {
    format!("{:?}", salle.lettres).contains(mot)
}

/// Le document revient à `avant`, d'un geste : la Time Machine.
pub(super) fn remonter(s: &mut Store, avant: &Project) {
    let edits = fondre_le_document(&s.project, avant, &s.project).a_envoyer;
    assert!(s.appliquer_comme_un_geste(Transaction { edits }));
}

/// Ce que Bob a chez lui après la reprise : rien du rideau, aucun onglet de plus.
pub(super) fn rien_chez(bob: &Store, t: &str) {
    assert_eq!(textes(bob, t), None);
    assert!(bob.rideaux_montrables("m").is_empty());
    assert_eq!(bob.onglets().count(), 1, "aucun onglet n'en naît");
}

/// **Le rideau personnel de Bob, dans celui d'Alice** : elle reprend le sien, celui de Bob garde une porte chez lui, et ne
/// part jamais — ni sur le moment, ni au retour suivant.
#[test]
fn scene_1_le_carnet_de_bob_dans_le_rideau_d_alice_reste_a_bob() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    bob.add_annotation(
        &nomme(&bob, &t),
        Annotation::membrane("mb", 0.0, 0.0, 400.0, 300.0),
    );
    let carnet = bob.creer_un_rideau("mb", a_bob(), 1).unwrap();
    ecrire(&mut bob, &carnet, "mon-carnet");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
    }
    rien_chez(&bob, &t);
    assert_eq!(bob.partage.as_ref().unwrap().portes_reposees.len(), 1);
    let ouvre = |bob: &Store| {
        let (_, membrane) = bob
            .membrane_du_rideau(&nomme(&bob, &carnet))
            .expect("il a une porte");
        assert_eq!(bob.rideaux_montrables(membrane).len(), 1);
        assert_eq!(textes(bob, &carnet), mots(&["mon-carnet"]));
    };
    ouvre(&bob);
    let mut bob = ferme(&bob);
    rentrer(&salle, &mut bob, salle.lettres.len(), "k8");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    ouvre(&bob);
    assert!(!dit(&salle, "mon-carnet"));
    assert_eq!(textes(&alice, &carnet), None);
}

/// **Bob revient, puis ferme dans la seconde** : sa lettre n'est pas partie, ses mots sont encore dans son document.
#[test]
fn scene_2_ferme_juste_apres_le_retour_rien_ne_se_perd() {
    let (mut salle, mut alice, bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut bob = ferme(&bob);
    ecrire(&mut bob, &t, "deux-heures");
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice]);
    rentrer(&salle, &mut bob, vu, "k4");
    let mut bob = ferme(&bob);
    rentrer(&salle, &mut bob, salle.lettres.len(), "k5");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(textes(&alice, &t), mots(&["secret", "deux-heures"]));
    rien_chez(&bob, &t);
}

/// **Alice remonte à un moment d'avant le partage** : son rideau est repris, pas « jamais ouvert » ; ce que Bob y écrivait
/// entre.
#[test]
fn scene_3_remonter_avant_le_partage_c_est_reprendre() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let avant = alice.project.clone();
    ouvrir(&mut alice, &t, Ouverture::Partage);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    ecrire(&mut bob, &t, "de-bob");
    remonter(&mut alice, &avant);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(textes(&alice, &t), mots(&["secret", "de-bob"]));
    rien_chez(&bob, &t);
}

/// **Bob remonte à un moment où il voyait le rideau** : il ne le rouvre à personne, lui compris.
#[test]
fn scene_3_bis_remonter_ne_rouvre_pas_le_rideau_d_un_autre() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let avant = bob.project.clone();
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    ecrire(&mut alice, &t, "a-elle");
    remonter(&mut bob, &avant);
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut bob, &mut alice]);
    }
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&alice, &t), mots(&["secret", "a-elle"]));
    rien_chez(&bob, &t);
    assert!(!dit(&salle, "a-elle"));
}

/// **Une note sortie du rideau, puis `Ctrl+Z`** : elle quitte le tableau commun, et rentre chez Alice.
#[test]
fn scene_4_ce_qu_on_avait_sorti_du_rideau_y_rentre() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let main = bob.project.boards[0].id.clone();
    ecrire(&mut bob, &t, "sortie");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    let i = bob
        .project
        .boards
        .iter()
        .position(|b| b.id == nomme(&bob, &t))
        .unwrap();
    let j = bob.project.boards[i].annotations.len() - 1;
    let note = bob.project.boards[i].annotations.pop().unwrap();
    let k = bob.project.boards[0].annotations.len();
    bob.project.boards[0].annotations.push(note.clone());
    bob.record_as_one_gesture(vec![
        Edit::Annotation {
            board: nomme(&bob, &t),
            slot: Slot::removed(j, note.clone()),
        },
        Edit::Annotation {
            board: main.clone(),
            slot: Slot::inserted(k, note),
        },
    ]);
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(textes(&alice, &t), mots(&["secret"]));
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    rien_chez(&bob, &t);
    assert!(bob.undo());
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut bob, &mut alice]);
    }
    assert_eq!(textes(&alice, &t), mots(&["secret", "sortie"]));
    for s in [&alice, &bob] {
        assert!(!textes(s, &main).unwrap().contains(&"sortie".to_string()));
    }
    rien_chez(&bob, &t);
}

/// **Défaire un geste qui n'était que dans un rideau repris ne fait rien** : on ne le verrait pas, et le mot est à Alice.
#[test]
fn scene_4_bis_defaire_dans_un_rideau_repris_ne_fait_rien() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    ecrire(&mut bob, &t, "de-bob");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(!bob.undo());
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(textes(&alice, &t), mots(&["secret", "de-bob"]));
}

/// **Alice reprend son rideau du mobile ; son fixe, fermé, y écrivait.** Ses mots y entrent comme ceux de Bob, puis le tableau
/// passe de côté chez lui : il ne s'écrit et ne se rouvre que du mobile, `Ctrl+Z` compris.
#[test]
fn scene_5_un_rideau_repris_ne_se_rouvre_que_la_ou_il_l_a_ete() {
    let (mut salle, mut mobile, mut bob, t) = avec_un_rideau_partage();
    let mut fixe = salle.rejoindre("f2", true);
    fixe.proprietaire = Some("Alice".into());
    let vu = salle.lettres.len();
    let mut fixe = ferme(&fixe);
    ecrire(&mut fixe, &t, "du-fixe");
    ouvrir(&mut mobile, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut mobile, &mut bob]);
    rentrer(&salle, &mut fixe, vu, "f3");
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
    }
    rien_chez(&bob, &t);
    assert_eq!(textes(&fixe, &t), None);
    assert!(textes(&mobile, &t).unwrap().contains(&"du-fixe".into()));
    ecrire(&mut mobile, &t, "du-mobile");
    assert!(!ouvrir(&mut fixe, &t, Ouverture::Partage));
    while fixe.undo() {}
    echanger(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
    assert_eq!(a_qui(&mobile, &t), Some(Ouverture::MoiSeul));
    assert!(!dit(&salle, "du-mobile"), "personne ne l'a montré");
    // Rouvert de là où il a été repris, il revient partout, entier.
    assert!(ouvrir(&mut mobile, &t, Ouverture::Partage));
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut mobile, &mut fixe, &mut bob]);
    }
    for s in [&mobile, &fixe, &bob] {
        let mut la = textes(s, &t).unwrap();
        la.sort();
        assert_eq!(la, ["du-fixe", "du-mobile", "secret"]);
        assert_eq!(s.rideaux_de("m").len(), 1);
    }
}

/// **Rouvert du mobile, repris du mobile, puis repris du fixe** : `Ctrl+Z` sur le mobile ne rouvre pas ce que le fixe tient, et ne
/// dit pas aux autres un rideau vide.
#[test]
fn scene_5_quater_ctrl_z_ne_rouvre_pas_ce_qu_un_autre_appareil_tient() {
    let (mut salle, mut mobile, mut bob, t) = avec_un_rideau_partage();
    let mut fixe = salle.rejoindre("f2", true);
    fixe.proprietaire = Some("Alice".into());
    for a_qui in [Ouverture::MoiSeul, Ouverture::Partage] {
        assert!(ouvrir(&mut mobile, &t, a_qui));
        echanger(&mut salle, &mut [&mut mobile, &mut fixe, &mut bob]);
    }
    assert!(ouvrir(&mut fixe, &t, Ouverture::MoiSeul));
    ecrire(&mut fixe, &t, "du-fixe");
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
    }
    for _ in 0..4 {
        mobile.undo();
        echanger(&mut salle, &mut [&mut mobile, &mut fixe, &mut bob]);
    }
    assert_eq!(a_qui(&fixe, &t), Some(Ouverture::MoiSeul));
    assert!(textes(&fixe, &t).unwrap().contains(&"secret".into()));
    assert!(textes(&fixe, &t).unwrap().contains(&"du-fixe".into()));
    assert!(!dit(&salle, "du-fixe"));
}

/// Alice a deux rideaux : celui que tous voient, et un à elle seule, qui dit ces mots.
pub(super) fn a_part(alice: &Store, t: &str, attendus: &[&str]) {
    let siens = alice.rideaux_de("m");
    assert_eq!(siens.len(), 2, "{siens:?}");
    let autre = siens
        .iter()
        .filter_map(|c| c.board_id.clone())
        .find(|b| *b != nomme(alice, t));
    let autre = autre.expect("un rideau à part");
    assert_eq!(a_qui(&alice, &autre), Some(Ouverture::MoiSeul));
    let mut la = textes(alice, &autre).unwrap();
    la.sort();
    assert_eq!(la, attendus);
    assert_eq!(alice.onglets().count(), 1, "aucun onglet n'en naît");
}

/// **Repris des deux appareils, chacun hors ligne**, puis rouvert de l'un : ce que l'autre y a écrit seul reste à elle, entier,
/// dans un rideau à part — qu'il soit là quand la réouverture arrive, ou fermé.
#[test]
fn scene_5_bis_repris_des_deux_cotes_ce_qui_est_seul_reste_seul() {
    for (ecrit, ferme_la) in [(true, true), (true, false), (false, true), (false, false)] {
        let (mut salle, mut mobile, mut bob, t) = avec_un_rideau_partage();
        let mut fixe = salle.rejoindre("f2", true);
        fixe.proprietaire = Some("Alice".into());
        ouvrir(&mut mobile, &t, Ouverture::MoiSeul);
        ouvrir(&mut fixe, &t, Ouverture::MoiSeul);
        for _ in 0..2 {
            echanger(&mut salle, &mut [&mut mobile, &mut bob, &mut fixe]);
        }
        if ecrit {
            ecrire(&mut fixe, &t, "a-moi");
        }
        let vu = salle.lettres.len();
        if ferme_la {
            fixe = ferme(&fixe);
        }
        assert!(ouvrir(&mut mobile, &t, Ouverture::Partage));
        echanger(&mut salle, &mut [&mut mobile, &mut bob]);
        if ferme_la {
            rentrer(&salle, &mut fixe, vu, "f3");
        }
        for _ in 0..2 {
            echanger(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
        }
        for s in [&fixe, &mobile, &bob] {
            assert_eq!(textes(s, &t), mots(&["secret"]));
        }
        assert_eq!(a_qui(&fixe, &t), Some(Ouverture::Partage));
        assert!(!dit(&salle, "a-moi"));
        if ecrit {
            a_part(&fixe, &t, &["a-moi", "secret"]);
        } else {
            assert_eq!(fixe.rideaux_de("m").len(), 1);
        }
    }
}

/// **Bob ramène son document à un moment où le rideau montré d'Alice disait autre chose** : le geste est refusé en entier.
/// Rien ne bouge, ni ici ni chez elle, rien ne part, et Glucose dit le nom d'Alice.
#[test]
fn scene_11_remonter_a_travers_un_rideau_montre_ne_change_rien() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ouvrir(&mut alice, &t, Ouverture::Montre);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let avant = bob.project.clone();
    ecrire(&mut alice, &t, "depuis");
    let main = bob.project.boards[0].id.clone();
    ecrire(&mut bob, &main, "au-tableau");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let (present, parties) = (bob.project.clone(), salle.lettres.len());
    let edits = fondre_le_document(&bob.project, &avant, &bob.project).a_envoyer;
    assert!(!bob.appliquer_comme_un_geste(Transaction { edits }));
    assert_eq!(bob.project, present);
    let refuse = bob.partage.as_ref().unwrap().rideau_refuse.clone();
    assert_eq!(refuse.as_deref(), Some("Alice"));
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(salle.lettres.len(), parties);
    assert_eq!(textes(&alice, &t), mots(&["secret", "depuis"]));
}

/// **Alice crée, partage, Bob y écrit ; elle fait deux fois `Ctrl+Z`** : le rideau se reprend, il ne disparaît pas avec les
/// mots de Bob.
#[test]
fn scene_7_deux_ctrl_z_ne_retirent_pas_les_mots_de_bob() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    ecrire(&mut bob, &t, "de-bob");
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    while alice.undo() {}
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(textes(&alice, &t).unwrap().contains(&"de-bob".to_string()));
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    rien_chez(&bob, &t);
}

/// **Bob revient sans passé commun** : le rideau repris ne revient chez personne, ses mots vont à Alice.
#[test]
fn scene_8_revenir_sans_passe_ne_rouvre_rien() {
    let (mut salle, mut alice, bob, t) = avec_un_rideau_partage();
    let mut bob = ferme(&bob);
    ecrire(&mut bob, &t, "de-bob");
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice]);
    let gestes: Vec<(u64, GestePartage)> = (salle.lettres[1..].iter())
        .filter_map(|(n, s)| match &s.envoi {
            Envoi::Geste(g) => Some((*n, g.clone())),
            _ => None,
        })
        .collect();
    let Envoi::Base(base) = &salle.lettres[0].1.envoi else {
        unreachable!()
    };
    let n = salle.lettres.len() as u64;
    let garde = CeQueLaSalleGarde {
        base,
        gestes: &gestes,
        n,
    };
    bob.revenir_dans_la_salle(garde, None, "k7", true).unwrap();
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut bob, &mut alice]);
    }
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert!(textes(&alice, &t).unwrap().contains(&"de-bob".to_string()));
    rien_chez(&bob, &t);
}

/// **Un dossier du rideau, renommé par Bob avant de savoir** : le nom arrive comme le reste.
#[test]
fn scene_9_le_nom_d_un_dossier_arrive_aussi() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    alice.create_folder(&nomme(&alice, &t), CanvasFolder::new("porte", "Dedans", ""));
    let dedans = alice.project.boards.last().unwrap().id.clone();
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    bob.rename_board(&nomme(&bob, &dedans), "Renommé");
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    let la = |s: &Store| {
        let dedans = nomme(s, &dedans);
        let b = s.project.boards.iter().find(|b| b.id == dedans);
        b.map(|b| b.name.clone())
    };
    assert_eq!(la(&alice).as_deref(), Some("Renommé"));
    assert_eq!(la(&bob), None);
}

/// **Alice change de nom après avoir repris** : il est toujours à elle, et ce qui arrive y entre.
#[test]
fn scene_10_changer_de_nom_ne_perd_pas_le_rideau_repris() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    ecrire(&mut bob, &t, "de-bob");
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    let neuf = CurtainOwner {
        id: "Alix".into(),
        name: "Alix".into(),
        color: "#ff0000".into(),
    };
    alice.changer_le_proprietaire("Alice", &neuf);
    alice.proprietaire = Some("Alix".into());
    ecrire(&mut alice, &t, "a-elle");
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
    }
    let mut la = textes(&alice, &t).unwrap();
    la.sort();
    assert_eq!(la, ["a-elle", "de-bob", "secret"]);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    rien_chez(&bob, &t);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t).map(|v| v.len()), Some(3));
}

/// **Changer de nom ne dit pas à la salle qu'un rideau personnel existe.**
#[test]
fn scene_10_bis_changer_de_nom_ne_dit_pas_un_rideau_personnel() {
    let (mut salle, mut alice, _, t) = avec_un_rideau();
    let neuf = CurtainOwner {
        id: "Alix".into(),
        name: "Alix".into(),
        color: "#ff0000".into(),
    };
    alice.changer_le_proprietaire("Alice", &neuf);
    alice.proprietaire = Some("Alix".into());
    salle.poster(&mut alice);
    assert!(!dit(&salle, &t));
    assert!(!dit(&salle, "Alix"));
}

/// **Bob retire la membrane où vit le rideau personnel d'Alice**, qu'il ne voit pas : elle revient avec lui, chez elle en
/// ligne comme à son retour, et le rideau ne part jamais. Repris ou jamais ouvert, c'est pareil.
#[test]
fn scene_12_retirer_la_membrane_ne_retire_pas_un_rideau_qu_on_ne_voit_pas() {
    for (ouvert_un_jour, au_loin) in [(false, false), (false, true), (true, false), (true, true)] {
        let cas = format!("ouvert un jour {ouvert_un_jour}, au loin {au_loin}");
        let (mut salle, mut alice, mut bob, t) = if ouvert_un_jour {
            avec_un_rideau_partage()
        } else {
            avec_un_rideau()
        };
        if ouvert_un_jour {
            ouvrir(&mut alice, &t, Ouverture::MoiSeul);
            echanger(&mut salle, &mut [&mut alice, &mut bob]);
        }
        ecrire(&mut alice, &t, "a-elle");
        salle.poster(&mut alice);
        let vu = salle.lettres.len();
        if au_loin {
            alice = ferme(&alice);
        }
        let main = bob.project.boards[0].id.clone();
        bob.remove_annotations(&main, &["m"]);
        salle.poster(&mut bob);
        if au_loin {
            rentrer(&salle, &mut alice, vu, "a4");
        }
        for _ in 0..2 {
            echanger(&mut salle, &mut [&mut alice, &mut bob]);
        }
        let (_, membrane) = alice.membrane_du_rideau(&nomme(&alice, &t)).expect(&cas);
        assert_eq!(alice.rideaux_montrables(membrane).len(), 1, "{cas}");
        assert_eq!(textes(&alice, &t), mots(&["secret", "a-elle"]), "{cas}");
        assert_eq!(alice.onglets().count(), 1, "{cas}");
        assert_eq!(
            alice.partage.as_ref().unwrap().portes_reposees.len(),
            1,
            "{cas}"
        );
        let mut alice = ferme(&alice);
        rentrer(&salle, &mut alice, salle.lettres.len(), "a5");
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(!dit(&salle, "a-elle"), "{cas}");
        rien_chez(&bob, &t);
        // Il s'ouvre encore comme un autre.
        assert!(ouvrir(&mut alice, &t, Ouverture::Partage), "{cas}");
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        assert_eq!(textes(&bob, &t), textes(&alice, &t), "{cas}");
        repris(&mut bob);
    }
}

/// **`Ctrl+Z` rend la membrane retirée** : le rideau d'Alice n'est pas en double, et reste à elle.
#[test]
fn scene_12_bis_rendre_la_membrane_ne_double_pas_le_rideau() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let main = bob.project.boards[0].id.clone();
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    bob.remove_annotations(&main, &["m"]);
    echanger(&mut salle, &mut [&mut bob, &mut alice]);
    assert!(bob.undo());
    for _ in 0..3 {
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
    }
    assert_eq!(textes(&alice, &main), textes(&bob, &main));
    let portes = crate::store::rideau_ouvert::fiches(&alice.project)
        .filter(|c| c.board_id.as_deref() == Some(nomme(&alice, &t).as_str()))
        .count();
    assert_eq!(portes, 1);
    assert_eq!(textes(&alice, &t), mots(&["secret"]));
    rien_chez(&bob, &t);
}

/// **Le rideau s'ouvre pendant que l'autre appareil d'Alice est fermé** : en revenant, il le découvre ; il ne le retire de
/// chez personne.
#[test]
fn scene_13_ouvert_pendant_l_absence_de_mon_autre_appareil_il_reste() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let mut fixe = salle.rejoindre("f2", true);
    fixe.proprietaire = Some("Alice".into());
    let vu = salle.lettres.len();
    let mut fixe = ferme(&fixe);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    rentrer(&salle, &mut fixe, vu, "f3");
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut fixe, &mut alice, &mut bob]);
    }
    for s in [&alice, &fixe, &bob] {
        assert_eq!(textes(s, &t), mots(&["secret"]));
        assert_eq!(s.rideaux_montrables("m").len(), 1);
    }
}

/// **Un même nom, puis un autre** : le mobile d'Alice change de nom, ou une homonyme venue après elle ; il signe d'Alix tous
/// les rideaux d'« Alice ». Sur le fixe, resté « Alice », le rideau repris est toujours à elle, et ce qu'elle y écrit
/// seule ne part ni sur le moment, ni à son retour.
#[test]
fn scene_14_un_homonyme_qui_change_de_nom_n_emporte_pas_le_rideau() {
    for au_loin in [false, true] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        ouvrir(&mut alice, &t, Ouverture::MoiSeul);
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        let mut autre = salle.rejoindre("h2", true);
        autre.proprietaire = Some("Alice".into());
        ecrire(&mut alice, &t, "a-moi");
        salle.poster(&mut alice);
        let vu = salle.lettres.len();
        if au_loin {
            alice = ferme(&alice);
        }
        let neuf = CurtainOwner {
            id: "Alix".into(),
            name: "Alix".into(),
            color: "#00ff00".into(),
        };
        autre.changer_le_proprietaire("Alice", &neuf);
        autre.proprietaire = Some("Alix".into());
        salle.poster(&mut autre);
        if au_loin {
            rentrer(&salle, &mut alice, vu, "a4");
        }
        echanger(&mut salle, &mut [&mut alice, &mut bob, &mut autre]);
        assert_eq!(
            a_qui(&alice, &t),
            Some(Ouverture::MoiSeul),
            "au loin {au_loin}"
        );
        ecrire(&mut alice, &t, "encore-a-moi");
        for marque in ["a5", "a6"] {
            for _ in 0..2 {
                echanger(&mut salle, &mut [&mut alice, &mut bob, &mut autre]);
            }
            let vu = salle.lettres.len();
            alice = ferme(&alice);
            rentrer(&salle, &mut alice, vu, marque);
        }
        echanger(&mut salle, &mut [&mut alice, &mut bob, &mut autre]);
        assert!(!dit(&salle, "a-moi"), "au loin {au_loin}");
        let mut la = textes(&alice, &t).unwrap();
        la.sort();
        assert_eq!(la, ["a-moi", "encore-a-moi", "secret"]);
        rien_chez(&bob, &t);
    }
}

/// **Montré, puis elle change de nom** : il reste à elle, elle y écrit, et Bob lit son nom d'aujourd'hui dans le refus.
#[test]
fn scene_10_ter_changer_de_nom_garde_le_rideau_montre() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ouvrir(&mut alice, &t, Ouverture::Montre);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let neuf = CurtainOwner {
        id: "Alix".into(),
        name: "Alix".into(),
        color: "#ff0000".into(),
    };
    alice.changer_le_proprietaire("Alice", &neuf);
    alice.proprietaire = Some("Alix".into());
    ecrire(&mut alice, &t, "d-alix");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre));
    assert_eq!(textes(&bob, &t), mots(&["secret", "d-alix"]));
    assert_eq!(bob.montre_par_un_autre(&nomme(&bob, &t)), Some("Alix"));
}
