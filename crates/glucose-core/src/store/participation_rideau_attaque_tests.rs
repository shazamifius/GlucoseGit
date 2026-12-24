//! **Les scènes de qui attaque la règle des noms** : chacune faisait sortir un rideau fermé, ou en laissait un onglet, avec
//! « un tableau fermé porte un nom d'ici » pour seule règle. La mort d'un nom, le retour par racine et le nom d'un tableau né
//! dans un rideau ouvert les ferment.

use super::partager_tests::{
    a_qui, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, mots, nomme, ouvrir, textes,
};
use super::retour_tests::{ferme, rentrer, rentrer_de};
use super::rideau_scenes::{a_bob, dit, remonter, rien_chez};
use super::tests::Salle;
use super::*;
use crate::store::Ouverture;
use crate::types::{Annotation, CanvasFolder};

fn deux_tours(salle: &mut Salle, a: &mut Store, b: &mut Store) {
    for _ in 0..2 {
        echanger(salle, &mut [&mut *a, &mut *b]);
    }
}

/// Aucun onglet que personne n'a créé.
fn un_seul_onglet(tous: &[&Store]) {
    for s in tous {
        assert_eq!(s.onglets().count(), 1, "un onglet que personne n'a créé");
    }
}

/// **Reprendre loin de la salle, pendant que Bob y écrit** : au retour, la reprise tient, et le mot de Bob entre. De même si
/// Glucose s'est arrêté net, avant que la salle ne réponde à l'ouverture.
#[test]
fn attaque_reprendre_loin_de_la_salle_tient_au_retour() {
    for arret_net in [false, true] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
        let avant = salle.lettres.len();
        assert!(ouvrir(&mut alice, &t, Ouverture::Partage));
        salle.poster(&mut alice);
        salle.livrer(&mut bob);
        let (vu, marques) = match arret_net {
            true => (avant, vec![alice.participant.clone().unwrap()]),
            false => (salle.lettres.len(), Vec::new()),
        };
        alice = ferme(&alice);
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        ecrire(&mut alice, &t, "seule");
        ecrire(&mut bob, &t, "de-bob");
        salle.poster(&mut bob);
        rentrer_de(&salle, &mut alice, (vu, &marques), "a8");
        deux_tours(&mut salle, &mut alice, &mut bob);
        assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
        let mut la = textes(&alice, &t).unwrap();
        la.sort();
        assert_eq!(la, ["de-bob", "secret", "seule"]);
        rien_chez(&bob, &t);
        un_seul_onglet(&[&alice]);
        assert!(!dit(&salle, "seule"));
    }
}

/// **Bob range les notes d'Alice dans un dossier, dans son rideau, pendant qu'elle le reprend** : le dossier meurt avec le
/// rideau, que sa lettre passe avant ou après la reprise.
#[test]
fn attaque_un_dossier_de_bob_ne_survit_pas_a_la_reprise() {
    for bob_d_abord in [true, false] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let ici = nomme(&bob, &t);
        bob.set_selected_annotation_ids(vec!["secret".into()]);
        bob.create_folder(&ici, CanvasFolder::new("porte", "Rangé", ""));
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        ecrire(&mut alice, &t, "seule");
        match bob_d_abord {
            true => {
                salle.poster(&mut bob);
                salle.poster(&mut alice);
            }
            false => {
                salle.poster(&mut alice);
                salle.poster(&mut bob);
            }
        }
        deux_tours(&mut salle, &mut alice, &mut bob);
        rien_chez(&bob, &t);
        un_seul_onglet(&[&alice, &bob]);
        let neuf = salle.rejoindre("n1", true);
        rien_chez(&neuf, &t);
        assert!(!dit(&salle, "seule"));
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

    assert!(ouvrir(&mut alice, &t, Ouverture::Partage));
    deux_tours(&mut salle, &mut alice, &mut bob);
    assert!(textes(&bob, &t).is_some());
    remonter(&mut alice, &ferme);
    deux_tours(&mut salle, &mut alice, &mut bob);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&alice, &t), mots(&["secret", "seule"]));
    rien_chez(&bob, &t);
    assert!(!dit(&salle, "seule"));
}

/// **Un nom mort ne renaît pas** : Bob supprime la membrane, Alice reprend, Bob défait — avant de le savoir, ou après. Et
/// l'ouverture que la salle répète ne rouvre rien.
#[test]
fn attaque_un_nom_mort_ne_renait_pas() {
    for bob_le_sait in [true, false] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let ouverture = salle.lettres.last().unwrap().1.clone();
        let main = bob.project.boards[0].id.clone();
        bob.remove_annotations(&main, &["m"]);
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        ecrire(&mut alice, &t, "seule");
        salle.poster(&mut alice);
        salle.poster(&mut bob);
        if bob_le_sait {
            deux_tours(&mut salle, &mut alice, &mut bob);
        }
        assert!(bob.undo() || bob_le_sait);
        deux_tours(&mut salle, &mut bob, &mut alice);
        rien_chez(&bob, &t);

        let n = salle.lettres.len() as u64 + 1;
        salle.lettres.push((n, ouverture));
        deux_tours(&mut salle, &mut alice, &mut bob);
        rien_chez(&bob, &t);
        assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
        assert_eq!(textes(&alice, &t), mots(&["secret", "seule"]));
        un_seul_onglet(&[&alice, &bob]);
        assert!(!dit(&salle, "seule"));
    }
}

/// **La membrane d'un carnet de Bob disait quelque chose dans le rideau d'Alice** : elle le reprend, le carnet se repose sur le
/// premier tableau, sans rien de ce que la membrane disait.
#[test]
fn attaque_une_porte_reposee_ailleurs_n_a_pas_de_titre() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let ici = nomme(&bob, &t);
    let mut titree = Annotation::membrane("mb", 0.0, 0.0, 400.0, 300.0);
    let Annotation::Membrane { text, .. } = &mut titree else {
        unreachable!()
    };
    *text = Some("un-titre".into());
    bob.add_annotation(&ici, titree);
    let carnet = bob.creer_un_rideau("mb", a_bob(), 1).unwrap();
    deux_tours(&mut salle, &mut bob, &mut alice);
    let vues = salle.lettres.len();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    deux_tours(&mut salle, &mut alice, &mut bob);
    assert!(bob.membrane_du_rideau(&nomme(&bob, &carnet)).is_some());
    let depuis = format!("{:?}", &salle.lettres[vues..]);
    assert!(!depuis.contains("un-titre"), "{depuis}");
    un_seul_onglet(&[&alice, &bob]);
}

/// **Le même rideau repris de ses deux appareils, puis rouvert des deux** : chacun garde une porte, et les reprendre les ferme
/// tous.
#[test]
fn attaque_repris_et_rouvert_de_deux_appareils_chacun_a_sa_porte() {
    let (mut salle, mut fixe, mut bob, t) = avec_un_rideau_partage();
    let mut mobile = salle.rejoindre("m2", true);
    mobile.proprietaire = Some("Alice".into());
    for s in [&mut fixe, &mut mobile] {
        assert!(ouvrir(s, &t, Ouverture::MoiSeul));
    }
    ecrire(&mut fixe, &t, "au-fixe");
    ecrire(&mut mobile, &t, "au-mobile");
    for s in [&mut fixe, &mut mobile] {
        assert!(ouvrir(s, &t, Ouverture::Partage));
    }
    for _ in 0..3 {
        echanger(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
    }
    un_seul_onglet(&[&fixe, &mobile, &bob]);
    let montres: Vec<String> = (bob.rideaux_de("m").iter())
        .filter_map(|c| c.board_id.clone())
        .collect();
    assert_eq!(montres.len(), 2, "deux reprises font deux rideaux");
    for nom in montres {
        assert!(fixe.ouvrir_mon_rideau(&nom, Ouverture::MoiSeul).is_some());
        for _ in 0..2 {
            echanger(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
        }
        assert!(!bob.project.boards.iter().any(|b| b.id == nom));
    }
    un_seul_onglet(&[&fixe, &mobile, &bob]);
    assert!(bob.rideaux_de("m").is_empty());
}

/// Une copie du document, revenue à un numéro d'avant la reprise, ne la défait pas.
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
    assert_eq!(textes(&copie, &t), None);
    assert_eq!(textes(&alice, &t), mots(&["secret", "seule"]));
}
