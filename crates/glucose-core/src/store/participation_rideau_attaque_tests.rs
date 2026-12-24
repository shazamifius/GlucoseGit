//! **Les scènes de qui attaque la règle des noms** : par la Time Machine, une lettre redite, une copie du document.

use super::partager_tests::{
    a_qui, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, mots, nomme, ouvrir, textes,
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
/// ouvert, un état où il était fermé le laisse tel qu'aujourd'hui, et ce qu'elle y avait écrit seule ne part pas.
#[test]
fn attaque_restaurer_ne_montre_rien() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let ouvert = alice.project.clone();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    deux_tours(&mut salle, &mut alice, &mut bob);
    ecrire(&mut alice, &t, "seule");
    deux_tours(&mut salle, &mut alice, &mut bob);
    let ferme = alice.project.clone();
    remonter(&mut alice, &ouvert);
    deux_tours(&mut salle, &mut alice, &mut bob);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    rien_chez(&bob, &t);

    alice.remove_annotations(&nomme(&alice, &t), &["seule"]);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut alice, &mut bob);
    assert!(textes(&bob, &t).is_some());
    remonter(&mut alice, &ferme);
    deux_tours(&mut salle, &mut alice, &mut bob);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre));
    assert_eq!(textes(&alice, &t), mots(&["ferme"]));
    assert_eq!(textes(&bob, &t), mots(&["ferme"]));
    assert!(!dit(&salle, "seule"));
}

/// **Un nom mort ne renaît pas** : l'ouverture que la salle numérote une seconde fois, après la reprise, ne rouvre rien.
#[test]
fn attaque_un_nom_mort_ne_renait_pas() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let ouverture = salle.lettres.last().unwrap().1.clone();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    deux_tours(&mut salle, &mut alice, &mut bob);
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
    deux_tours(&mut salle, &mut alice, &mut bob);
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

/// **La copie d'un document où mon rideau est ouvert, sur un autre appareil** : la demande reste sur le mien ; au retour, elle ne retire pas ce qu'elle n'a pas
/// ouvert, si elle n'est pas du même propriétaire.
#[test]
fn attaque_la_copie_d_un_autre_ne_reprend_pas_mon_rideau() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut copie = ferme(&alice);
    assert!(ouvrir(&mut copie, &t, Ouverture::MoiSeul));
    copie.reprises.clear();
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

/// **Bob retire la membrane sans avoir reçu l'ouverture**, avant elle ou après, et Alice n'est plus là pour la rendre : elle
/// revient chez tous avec le rideau, au même numéro. Un texte écrit dedans se lit, et rien ne devient un onglet.
#[test]
fn attaque_une_membrane_retiree_sans_voir_l_ouverture_revient_avec_le_rideau() {
    for bob_d_abord in [true, false] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
        let main = bob.project.boards[0].id.clone();
        bob.remove_annotations(&main, &["m"]);
        if bob_d_abord {
            salle.poster(&mut bob);
        }
        assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
        salle.poster(&mut alice);
        salle.poster(&mut bob);
        salle.livrer(&mut bob);
        let neuf = salle.rejoindre("n1", true);
        for qui in [&bob, &neuf] {
            assert_eq!(
                textes(qui, &t),
                mots(&["ferme"]),
                "Bob d'abord : {bob_d_abord}"
            );
            assert!(qui.membrane_du_rideau(&nomme(qui, &t)).is_some());
            assert_eq!(qui.onglets().count(), 1);
        }
        assert_eq!(
            bob.project.boards[0].annotations,
            neuf.project.boards[0].annotations
        );
    }
}

/// **Alice ouvre puis reprend sans que rien ne soit encore parti, et Bob a retiré la membrane** : ses deux lettres disent la même
/// chose à tous. La membrane revient chez Bob et chez qui arrive, comme chez elle ; le rideau, chez elle seule.
#[test]
fn attaque_ouvert_puis_repris_avant_l_envoi_la_membrane_revient_a_tous() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let main = bob.project.boards[0].id.clone();
    bob.remove_annotations(&main, &["m"]);
    salle.poster(&mut bob);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
    }
    let neuf = salle.rejoindre("n1", true);
    assert_eq!(textes(&alice, &t), mots(&["ferme"]));
    for qui in [&alice, &bob, &neuf] {
        assert!(qui.project.boards[0].annotation("m").is_some());
        assert_eq!(qui.onglets().count(), 1);
    }
    for qui in [&bob, &neuf] {
        assert_eq!(textes(qui, &t), None);
    }
}
