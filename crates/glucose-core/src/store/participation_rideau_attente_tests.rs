//! **Ce que la relecture du noyau a lu (24/12)**, chaque scène jouée : surtout ce qu'on fait pendant qu'une reprise attend.

use super::partager_tests::{
    a_alice, a_qui, avec_un_rideau, avec_un_rideau_partage, ecrire, nomme, ouvrir, textes,
};
use super::retour_tests::ecart::refuser;
use super::retour_tests::{ferme, rentrer};
use super::rideau_retour::{deux_tours, dit_a_la_salle, dit_ici};
use super::rideau_scenes::remonter;
use crate::curtain_model::CurtainOwner;
use crate::store::{Ouverture, Retenue};
use crate::types::{Annotation, CanvasFolder};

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
        assert!(bob.try_remove_board(&main).is_ok(), "{cas}");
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

fn alix() -> CurtainOwner {
    CurtainOwner {
        id: "Alix".into(),
        name: "Alix".into(),
        color: "#00ff00".into(),
    }
}

/// **2. Alice change de nom pendant que sa reprise est en route** : ce rideau et celui qui vit ailleurs portent son nom d'aujourd'hui,
/// et se montrent.
#[test]
fn attente_2_changer_de_nom_pendant_la_reprise_garde_les_rideaux() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let main = alice.project.boards[0].id.clone();
    alice.add_annotation(&main, Annotation::membrane("m3", 500.0, 0.0, 200.0, 200.0));
    alice.creer_un_rideau("m3", a_alice(), 3).unwrap();
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    alice.changer_le_proprietaire("Alice", &alix());
    alice.proprietaire = Some("Alix".into());
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    for m in ["m", "m3"] {
        assert_eq!(alice.rideaux_montrables(m).len(), 1, "{m} : il se cache");
        assert_eq!(alice.rideaux_de(m)[0].owner_name, "Alix", "{m}");
    }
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

/// **6. La salle dit « lecture seule » pendant qu'une ouverture attend son numéro** : le rideau se referme ici, entier.
#[test]
fn attente_6_une_ouverture_refusee_se_referme() {
    let (salle, mut alice, _bob, t) = avec_un_rideau();
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    alice.partager_les_gestes();
    alice.prendre_les_sortants();
    refuser(&salle, &mut alice);
    assert_eq!(textes(&alice, &t), Some(vec!["ferme".to_string()]));
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
}

/// **7. Ouvrir, perdre le réseau, `Ctrl+Z`** : il dit pourquoi il ne reprend pas, autant de fois qu'on appuie, et le pas reste. Relié
/// de nouveau, il reprend.
#[test]
fn attente_7_sans_reseau_ctrl_z_ne_reprend_pas_et_garde_son_pas() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    alice.relier_a_la_salle(false);
    for _ in 0..2 {
        assert!(!alice.undo());
        let retenu = alice.rideau_retenu.take();
        assert_eq!(retenu, Some(Retenue::ReprendreLoinDeLaSalle));
    }
    alice.relier_a_la_salle(true);
    assert!(alice.undo());
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert!(!dit_ici(&bob, "ferme"));
}

/// **9. La salle refuse d'écrire pendant qu'une reprise est en route** : l'attente finit.
#[test]
fn attente_9_le_refus_de_la_salle_finit_l_attente() {
    let (salle, mut alice, _bob, t) = avec_un_rideau_partage();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    alice.prendre_les_sortants();
    refuser(&salle, &mut alice);
    assert!(!alice.reprise_demandee(&nomme(&alice, &t)));
}

/// **11. Elle ne fait que lire ce canevas, et change de nom** (🐞 315) : ses rideaux fermés se montrent toujours, à son nom neuf.
#[test]
fn attente_11_un_lecteur_qui_change_de_nom_garde_ses_rideaux() {
    let (salle, mut alice, _bob, _) = avec_un_rideau();
    refuser(&salle, &mut alice);
    alice.changer_le_proprietaire("Alice", &alix());
    alice.proprietaire = Some("Alix".into());
    let montres = alice.rideaux_montrables("m");
    assert_eq!(montres.len(), 1);
    assert_eq!(montres[0].owner_name, "Alix", "son nom d'aujourd'hui");
    assert!(alice.prendre_les_sortants().is_empty(), "rien ne part");
}

/// **11 bis. Le nom tapé ne dit plus à qui est un rideau** (🐞 315) : la fiche garde l'ancien, ou le fichier vient de quelqu'un
/// d'autre ; le rideau est sur ce disque, il se montre fermé, au nom de qui l'a fait. Chez Bob, qui n'a pas son tableau, rien.
#[test]
fn attente_11_bis_un_rideau_d_ici_se_montre_sous_un_autre_nom() {
    let (_salle, alice, bob, t) = avec_un_rideau();
    let mut copie = ferme(&alice);
    for nom in ["Alix", "Bob"] {
        copie.proprietaire = Some(nom.into());
        let montres = copie.rideaux_montrables("m");
        assert_eq!(montres.len(), 1, "caché à {nom}");
        assert_eq!(montres[0].owner_name, "Alice", "son étiquette");
        assert_eq!(copie.mon_rideau(&t), Some(Ouverture::MoiSeul));
    }
    assert!(bob.rideaux_montrables("m").is_empty());
}

/// **12. Une membrane où elle a ouvert un rideau depuis son mobile, et un autre, fermé, d'ici** : retirée d'ici avec son accord,
/// `Ctrl+Z` rend la membrane et le rideau d'ici, avec ses mots. Celui du mobile ne revient pas : il n'est qu'à lui.
#[test]
fn attente_12_annuler_rend_ce_qui_etait_d_ici() {
    let (mut salle, mut mobile, mut bob, t) = avec_un_rideau_partage();
    let mut fixe = salle.rejoindre("f2", true);
    fixe.proprietaire = Some("Alice".into());
    fixe.appareil = "fixe000000".into();
    let main = fixe.project.boards[0].id.clone();
    let d_ici = fixe.creer_un_rideau("m", a_alice(), 2).unwrap();
    ecrire(&mut fixe, &d_ici, "d-ici");
    deux_tours(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
    let emportes = (
        fixe.rideaux_emportes(&main, &["m".into()]).0,
        fixe.rideaux_d_ici_emportes(&main, &["m".into()]),
    );
    assert_eq!(emportes, (1, 1), "la question nomme les deux");
    fixe.en_l_emportant(|s| s.remove_annotations(&main, &["m"]));
    assert!(
        !dit_ici(&fixe, "d-ici") && textes(&fixe, &t).is_none(),
        "aveugle"
    );
    deux_tours(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
    assert!(fixe.undo(), "Ctrl+Z ne rend rien");
    deux_tours(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
    assert!(dit_ici(&fixe, "d-ici"), "le rideau d'ici est perdu");
    assert_eq!(fixe.rideaux_montrables("m").len(), 1);
    assert_eq!(textes(&bob, &t), None, "celui du mobile est revenu");
    assert_eq!(fixe.onglets().count(), 1, "un onglet de plus");
    assert!(!dit_a_la_salle(&salle, "d-ici"));
}

/// **8. Un mot écrit juste avant la reprise**, et la lettre d'un autre numérotée avant les deux ; tout revient au même tour. Rien ne se
/// refait sous un nom ouvert, rien ne se perd chez Alice.
#[test]
fn attente_8_une_lettre_partie_juste_avant_ne_se_rejoue_pas_apres() {
    for un_autre in [true, false] {
        let cas = format!("Bob écrit : {un_autre}");
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let main = bob.project.boards[0].id.clone();
        if un_autre {
            ecrire(&mut bob, &main, "de-bob");
        }
        ecrire(&mut alice, &t, "juste-avant");
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul), "{cas}");
        salle.poster(&mut bob);
        salle.poster(&mut alice);
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul), "{cas}");
        assert!(dit_ici(&alice, "juste-avant"), "{cas} : perdu chez elle");
        assert!(!dit_ici(&bob, "juste-avant"), "{cas} : encore chez Bob");
        for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
            assert_eq!(s.onglets().count(), 1, "{cas} : un onglet de plus, {qui}");
        }
        let ouverts = (alice.project.boards.iter())
            .filter(|b| crate::store::noms_de_tableaux::ouvert_dit(&b.id).is_some());
        assert_eq!(ouverts.count(), 0, "{cas} : resté sous un nom ouvert");
    }
}
