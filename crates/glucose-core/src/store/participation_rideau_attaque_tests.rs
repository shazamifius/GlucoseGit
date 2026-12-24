//! **Les scènes de qui attaque la règle des noms** : par la Time Machine, une lettre redite, une copie du document.

use super::partager_tests::{
    a_qui, avec_un_rideau_partage, echanger, ecrire, mots, ouvrir, textes,
};
use super::retour_tests::{ferme, rentrer};
use super::rideau_scenes::{dit, remonter, rien_chez};
use super::tests::Salle;
use super::*;
use crate::store::Ouverture;

fn deux_tours(salle: &mut Salle, a: &mut Store, b: &mut Store) {
    for _ in 0..2 {
        echanger(salle, &mut [&mut *a, &mut *b]);
    }
}


/// **La Time Machine d'Alice ne change pas à qui son rideau est ouvert** : fermé, un état où il était ouvert ne le rouvre pas ;
/// ouvert, un état où il était fermé le reprend, et ce qu'elle y avait écrit seule ne part pas.
#[test]
fn attaque_restaurer_ne_montre_rien() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let ouvert = alice.project.clone();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    ecrire(&mut alice, &t, "seule");
    deux_tours(&mut salle, &mut alice, &mut bob);
    let ferme = alice.project.clone();
    remonter(&mut alice, &ouvert);
    deux_tours(&mut salle, &mut alice, &mut bob);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    rien_chez(&bob, &t);

    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut alice, &mut bob);
    assert!(textes(&bob, &t).is_some());
    remonter(&mut alice, &ferme);
    deux_tours(&mut salle, &mut alice, &mut bob);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&alice, &t), mots(&["ferme", "seule"]));
    rien_chez(&bob, &t);
    assert!(!dit(&salle, "seule"));
}


/// **Un nom mort ne renaît pas** : l'ouverture que la salle numérote une seconde fois, après la reprise, ne rouvre rien.
#[test]
fn attaque_un_nom_mort_ne_renait_pas() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let ouverture = salle.lettres.last().unwrap().1.clone();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    ecrire(&mut alice, &t, "seule");
    deux_tours(&mut salle, &mut alice, &mut bob);
    let n = salle.lettres.len() as u64 + 1;
    salle.lettres.push((n, ouverture));
    deux_tours(&mut salle, &mut alice, &mut bob);
    let neuf = salle.rejoindre("n1", true);
    let mut absent = ferme(&bob);
    rentrer(&salle, &mut absent, 1, "k8");
    for s in [&bob, &neuf, &absent] {
        rien_chez(s, &t);
    }
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&alice, &t), mots(&["ferme", "seule"]));
    assert_eq!(alice.rideaux_de("m").len(), 1);
}

/// **Une copie du document, d'avant la reprise, ne la défait pas** : chez elle, ce que la salle n'a plus se ferme.
#[test]
fn attaque_une_copie_d_avant_ne_defait_pas_la_reprise() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let (mut copie, vu) = (ferme(&alice), salle.lettres.len());
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    ecrire(&mut alice, &t, "seule");
    deux_tours(&mut salle, &mut alice, &mut bob);
    rentrer(&salle, &mut copie, vu, "c1");
    deux_tours(&mut salle, &mut copie, &mut bob);
    salle.livrer(&mut alice);
    rien_chez(&bob, &t);
    assert_eq!(a_qui(&copie, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&copie, &t), mots(&["ferme"]));
    assert_eq!(copie.rideaux_refermes, 1, "elle le dit");
    assert_eq!(textes(&alice, &t), mots(&["ferme", "seule"]));
}

/// **La copie d'un document où mon rideau est fermé, sur un autre appareil** : au retour, elle ne retire pas ce qu'elle n'a pas
/// ouvert, si elle n'est pas du même propriétaire.
#[test]
fn attaque_la_copie_d_un_autre_ne_reprend_pas_mon_rideau() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut copie = ferme(&alice);
    assert!(ouvrir(&mut copie, &t, Ouverture::MoiSeul));
    (copie.appareil, copie.proprietaire) = ("ailleurs00".into(), Some("Eve".into()));
    rentrer(&salle, &mut copie, vu, "e1");
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut copie, &mut alice, &mut bob]);
    }
    for s in [&alice, &bob] {
        assert_eq!(textes(s, &t), mots(&["ferme"]));
        assert_eq!(s.rideaux_montrables("m").len(), 1);
    }
}
