//! **Ce que la relecture du noyau a lu (24/12)**, chaque scène jouée : surtout ce qu'on fait pendant qu'une reprise attend.

use super::partager_tests::{
    a_alice, a_qui, avec_un_rideau, avec_un_rideau_partage, ecrire, nomme, ouvrir, textes,
};
use super::retour_tests::{ferme, rentrer};
use super::rideau_retour::{deux_tours, dit_a_la_salle, dit_ici};
use super::rideau_scenes::remonter;
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::{Ouverture, Retenue};
use crate::types::{Annotation, CanvasFolder};

/// Dans le rideau ouvert `t` d'Alice, une membrane « m2 » et son rideau, fermé, avec « au-fond ».
fn avec_un_rideau_dedans(alice: &mut Store, t: &str) -> String {
    let la = nomme(alice, t);
    alice.add_annotation(&la, Annotation::membrane("m2", 0.0, 0.0, 200.0, 200.0));
    let dedans = alice.creer_un_rideau("m2", a_alice(), 2).unwrap();
    ecrire(alice, &dedans, "au-fond");
    dedans
}

/// **1. Bob supprime l'onglet où vit le rideau d'Alice**, le premier : la membrane revient sur l'onglet qui reste, jamais dans
/// le rideau qu'elle ouvre ; le ménage d'après n'emporte rien. Fermé ou ouvert, en ligne ou au retour.
#[test]
fn attente_1_un_rideau_n_est_jamais_sa_propre_porte() {
    for (montre, loin) in [(false, false), (false, true), (true, false), (true, true)] {
        let cas = format!("montré : {montre}, loin : {loin}");
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
        let main = alice.project.boards[0].id.clone();
        let reste = alice.add_board("B");
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        let vu = salle.lettres.len();
        assert!(bob.remove_board(&main), "{cas}");
        if montre {
            // Bob ne le sait pas encore : sa suppression part la première.
            assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
        }
        salle.poster(&mut bob);
        if loin {
            alice = ferme(&alice);
            rentrer(&salle, &mut alice, vu, "a8");
        }
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        let la = nomme(&alice, &t);
        let porte = alice.membrane_du_rideau(&la);
        assert_eq!(porte, Some((reste.as_str(), "m")), "{cas}");
        // Loin des membranes : un dossier prend ce qu'il recouvre.
        let mut loin_d_elles = CanvasFolder::new("f", "Dossier", "");
        loin_d_elles.x = 5000.0;
        alice.create_folder(&reste, loin_d_elles);
        alice.remove_folders(&reste, &["f"]);
        assert!(dit_ici(&alice, "ferme"), "{cas} : le ménage l'emporte");
    }
}

/// **2. Alice change de nom pendant que sa reprise attend** : le rideau fermé porte son nom d'aujourd'hui, et se montre.
#[test]
fn attente_2_changer_de_nom_pendant_la_reprise_garde_le_rideau() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    alice.relier_a_la_salle(false);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    let neuf = CurtainOwner {
        id: "Alix".into(),
        name: "Alix".into(),
        color: "#00ff00".into(),
    };
    alice.changer_le_proprietaire("Alice", &neuf);
    alice.proprietaire = Some("Alix".into());
    alice.relier_a_la_salle(true);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(alice.rideaux_montrables("m").len(), 1, "il ne se voit plus");
    assert_eq!(alice.rideaux_de("m")[0].owner_name, "Alix");
}

/// **3. Un rideau fermé, supprimé, un autre ouvert depuis ; Alice remonte avant, puis `Ctrl+Z`** : le second revient.
#[test]
fn attente_3_remonter_puis_annuler_rend_le_rideau_ouvert_depuis() {
    let (mut salle, mut alice, mut bob, _) = avec_un_rideau();
    let main = alice.project.boards[0].id.clone();
    let alors = alice.project.clone();
    alice.remove_annotations(&main, &["m"]);
    alice.add_annotation(&main, Annotation::membrane("m3", 500.0, 0.0, 200.0, 200.0));
    let r = alice.creer_un_rideau("m3", a_alice(), 3).unwrap();
    ecrire(&mut alice, &r, "depuis");
    assert!(ouvrir(&mut alice, &r, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    remonter(&mut alice, &alors);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(!dit_ici(&alice, "depuis"), "aveugle");
    assert!(alice.undo());
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&alice, "depuis"), "Ctrl+Z ne le rend pas");
}

/// **4. Ouvrir un rideau posé dans un rideau dont la reprise attend** : refusé, et dit ; rien de lui ne part, ni ne naît chez Bob.
#[test]
fn attente_4_rien_ne_s_ouvre_dans_un_rideau_qu_on_reprend() {
    for relie in [true, false] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let dedans = avec_un_rideau_dedans(&mut alice, &t);
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        alice.relier_a_la_salle(relie);
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        let la = nomme(&alice, &dedans);
        if relie {
            assert_eq!(alice.ce_qui_le_retient(&la), Some(Retenue::RepriseDemandee));
        }
        assert!(!ouvrir(&mut alice, &dedans, Ouverture::Montre));
        alice.relier_a_la_salle(true);
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(!dit_a_la_salle(&salle, "au-fond"), "relié {relie} : parti");
        assert_eq!(
            bob.onglets().count(),
            1,
            "relié {relie} : un onglet de plus"
        );
        assert!(dit_ici(&alice, "au-fond"));
    }
}

/// **5. Un rideau ouvert dans le rideau qu'on reprend** ne s'écrit plus non plus : ce qu'on y écrirait partirait.
#[test]
fn attente_5_la_reprise_vaut_pour_ce_que_le_rideau_contient() {
    for relie in [true, false] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let dedans = avec_un_rideau_dedans(&mut alice, &t);
        assert!(ouvrir(&mut alice, &dedans, Ouverture::Montre));
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(dit_ici(&bob, "au-fond"), "aveugle");
        alice.relier_a_la_salle(relie);
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        assert!(alice.reprise_demandee(&nomme(&alice, &dedans)));
        ecrire(&mut alice, &dedans, "pendant");
        assert_eq!(alice.rideau_retenu.take(), Some(Retenue::RepriseDemandee));
        alice.relier_a_la_salle(true);
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(!dit_a_la_salle(&salle, "pendant"), "relié {relie}");
        assert!(!dit_ici(&bob, "au-fond"), "relié {relie}");
    }
}

/// **6. La salle dit « lecture seule » pendant qu'une ouverture attend son numéro** : le rideau se referme ici, entier.
#[test]
fn attente_6_une_ouverture_refusee_se_referme() {
    let (_salle, mut alice, _bob, t) = avec_un_rideau();
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    alice.partager_les_gestes();
    alice.prendre_les_sortants();
    alice.la_salle_refuse_d_ecrire();
    assert_eq!(textes(&alice, &t), Some(vec!["ferme".to_string()]));
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
}

/// **7. Ouvrir, perdre le réseau, `Ctrl+Z`, `Ctrl+Z`** : le premier demande la reprise, le second la retire. Aucun ne se tait.
#[test]
fn attente_7_la_demande_de_ctrl_z_se_retire_par_ctrl_z() {
    let (_salle, mut alice, _bob, t) = avec_un_rideau_partage();
    alice.relier_a_la_salle(false);
    assert!(alice.undo());
    let la = nomme(&alice, &t);
    assert!(alice.reprise_demandee(&la));
    assert!(alice.undo());
    assert!(!alice.reprise_demandee(&la));
    ecrire(&mut alice, &t, "encore");
    assert!(dit_ici(&alice, "encore"), "il s'écrit de nouveau");
}
