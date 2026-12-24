//! **Un rideau ouvert, et son propriétaire qui revient** : les scènes que la relecture du retour a trouvées. Chacune finit de
//! même : repris, il n'est plus chez personne d'autre ; ouvert, il a sa porte ; et aucun mot ne disparaît.

use super::partager_tests::{
    a_alice, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, nomme, ouvrir, textes,
};
use super::retour_tests::{ferme, rentrer, rentrer_de};
use super::rideaux::poster_sauf;
use super::tests::Salle;
use super::*;
use crate::store::{CeQueLaSalleGarde, Ouverture};
use crate::types::Annotation;

/// Le texte de ce nœud, dans tout le document.
fn dit_ici(s: &Store, mot: &str) -> bool {
    format!("{:?}", s.project.boards).contains(mot)
}

fn dit_a_la_salle(salle: &Salle, mot: &str) -> bool {
    format!("{:?}", salle.lettres).contains(mot)
}

fn recrire(s: &mut Store, tableau: &str, id: &str, mot: &str) {
    s.update_annotation(&nomme(s, tableau), id, |a| {
        *a = Annotation::text(id, 0.0, 0.0, mot);
    });
}

fn deux_tours(salle: &mut Salle, tous: &mut [&mut Store]) {
    for _ in 0..2 {
        echanger(salle, tous);
    }
}

/// Aucun tableau que rien n'ouvre : le premier, puis des rideaux qui ont leur porte.
fn rien_sans_porte(s: &Store, qui: &str) {
    for b in &s.project.boards[1..] {
        assert!(
            s.membrane_du_rideau(&b.id).is_some(),
            "{qui} : {} est un onglet de plus",
            b.id
        );
    }
}

/// **1. Un rideau ouvert dans un rideau ouvert.** Alice reprend celui du dehors loin de la salle, pendant que Bob écrit dans
/// celui du dedans : plus rien des deux n'est chez Bob.
#[test]
fn retour_1_reprendre_loin_de_la_salle_reprend_aussi_le_rideau_du_dedans() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let la = nomme(&alice, &t);
    alice.add_annotation(&la, Annotation::membrane("m2", 0.0, 0.0, 200.0, 200.0));
    let dedans = alice.creer_un_rideau("m2", a_alice(), 2).unwrap();
    ecrire(&mut alice, &dedans, "au-fond");
    assert!(ouvrir(&mut alice, &dedans, Ouverture::Partage));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&bob, "au-fond"), "aveugle");
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    ecrire(&mut bob, &dedans, "de-bob");
    echanger(&mut salle, &mut [&mut bob]);
    rentrer(&salle, &mut alice, vu, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(bob.project.boards.len(), 1, "rien ne reste chez Bob");
    assert!(dit_ici(&alice, "au-fond"), "elle garde tout");
}

/// **2. Le même texte récrit des deux côtés, Alice revient** : ce qu'elle a écrit reste, et ce qui est parti de chez Bob n'est
/// pas perdu.
#[test]
fn retour_2_recrit_des_deux_cotes_alice_revient_rien_ne_disparait() {
    let (mut salle, alice, mut bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut alice = ferme(&alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    recrire(&mut alice, &t, "secret", "d-elle");
    recrire(&mut bob, &t, "secret", "de-lui");
    echanger(&mut salle, &mut [&mut bob]);
    rentrer(&salle, &mut alice, vu, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&alice, "d-elle"));
    let parti = dit_a_la_salle(&salle, "de-lui");
    assert_eq!(dit_ici(&alice, "de-lui"), parti, "ce que Bob a dit");
}

/// **2 bis. Bob revient** : ce qu'elle a écrit une fois seule n'est remplacé par personne.
#[test]
fn retour_2_bis_recrit_des_deux_cotes_bob_revient_le_sien_reste() {
    let (mut salle, mut alice, bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut bob = ferme(&bob);
    recrire(&mut bob, &t, "secret", "de-lui");
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    recrire(&mut alice, &t, "secret", "d-elle");
    echanger(&mut salle, &mut [&mut alice]);
    rentrer(&salle, &mut bob, vu, "k4");
    deux_tours(&mut salle, &mut [&mut bob, &mut alice]);
    assert!(dit_ici(&alice, "d-elle"), "remplacé sans un mot");
    let parti = dit_a_la_salle(&salle, "de-lui");
    assert_eq!(dit_ici(&alice, "de-lui"), parti, "ce que Bob a dit");
    assert!(!dit_a_la_salle(&salle, "d-elle"));
}

/// **3. Une lettre refusée retient la borne avant l'ouverture** : la reprise faite loin de la salle vaut quand même, et ce
/// qu'elle contient reste.
#[test]
fn retour_3_une_borne_basse_ne_defait_pas_la_reprise() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let borne = salle.lettres.len();
    assert!(ouvrir(&mut alice, &t, Ouverture::Partage));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let mut alice = ferme(&alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    ecrire(&mut alice, &t, "a-elle");
    rentrer(&salle, &mut alice, borne, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(bob.project.boards.len(), 1, "il est repris chez Bob");
    let la = textes(&alice, &t).expect("il est chez elle");
    assert_eq!(la, ["secret", "a-elle"]);
    assert!(!dit_a_la_salle(&salle, "a-elle"));
}

/// **4. Même borne, chez Bob** : ce qu'il a écrit et envoyé n'est pas perdu.
#[test]
fn retour_4_une_borne_basse_ne_perd_pas_un_mot() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let borne = salle.lettres.len();
    assert!(ouvrir(&mut alice, &t, Ouverture::Partage));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let mut bob = ferme(&bob);
    ecrire(&mut bob, &t, "de-bob");
    let ecrit = dit_ici(&bob, "de-bob");
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    echanger(&mut salle, &mut [&mut alice]);
    rentrer(&salle, &mut bob, borne, "k4");
    deux_tours(&mut salle, &mut [&mut bob, &mut alice]);
    let garde = dit_ici(&alice, "de-bob") || dit_ici(&bob, "de-bob");
    assert_eq!(garde, ecrit, "son mot n'est plus nulle part");
}

/// **5. La lettre du retour se perd deux fois** : la reprise finit quand même par arriver, entière.
#[test]
fn retour_5_la_reprise_perdue_deux_fois_arrive_entiere() {
    let (mut salle, alice, mut bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let main = alice.project.boards[0].id.clone();
    let mut alice = ferme(&alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    rentrer(&salle, &mut alice, vu, "a8");
    for id in ["un", "deux"] {
        alice.partager_les_gestes();
        ecrire(&mut alice, &main, id);
        poster_sauf(1, &mut salle, &mut alice);
        salle.livrer(&mut alice);
    }
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(bob.project.boards.len(), 1, "son tableau");
    assert!(bob.rideaux_de("m").is_empty(), "sa fiche");
}

/// **6. Alice retire loin de la salle la membrane de son rideau ouvert**, pendant que Bob touche à l'un ou à l'autre : il ne
/// reste pas un onglet que personne ne peut plus fermer.
#[test]
fn retour_6_la_membrane_retiree_loin_de_la_salle_ne_laisse_pas_un_onglet() {
    for deplacee in [false, true] {
        let (mut salle, alice, mut bob, t) = avec_un_rideau_partage();
        let main = alice.project.boards[0].id.clone();
        let vu = salle.lettres.len();
        let mut alice = ferme(&alice);
        alice.remove_annotations(&main, &["m"]);
        match deplacee {
            true => bob.update_annotation(&main, "m", |a| {
                a.translate(40.0, 0.0);
            }),
            false => ecrire(&mut bob, &t, "de-bob"),
        };
        echanger(&mut salle, &mut [&mut bob]);
        rentrer(&salle, &mut alice, vu, "a8");
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
            rien_sans_porte(s, &format!("{qui}, déplacée : {deplacee}"));
        }
        assert_eq!(alice.project.boards.len(), bob.project.boards.len());
    }
}

/// **7. L'ouverture est partie, et le courant a coupé avant qu'elle ne soit dans le fichier** : personne n'a repris ce rideau,
/// il reste ouvert.
#[test]
fn retour_7_une_ouverture_pas_ecrite_n_est_pas_une_reprise() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let vu = salle.lettres.len();
    let avant = ferme(&alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::Partage));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let mut alice = avant;
    rentrer_de(&salle, &mut alice, (vu, &["a7".into()]), "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        assert_eq!(textes(s, &t), Some(vec!["secret".into()]), "{qui}");
        rien_sans_porte(s, qui);
    }
}

/// **7 bis. Repris de deux appareils, rouvert de l'un, dans une salle remplie à nouveau** : l'autre, en revenant, ne ferme pas
/// ce que le premier a rouvert.
#[test]
fn retour_7_bis_une_salle_remplie_a_nouveau_garde_la_reouverture() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let mut mobile = salle.rejoindre("m2", true);
    mobile.proprietaire = Some("Alice".into());
    let mut loin = ferme(&alice);
    assert!(ouvrir(&mut loin, &t, Ouverture::MoiSeul));
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    deux_tours(&mut salle, &mut [&mut alice, &mut mobile, &mut bob]);
    assert!(ouvrir(&mut alice, &t, Ouverture::Partage));
    deux_tours(&mut salle, &mut [&mut alice, &mut mobile, &mut bob]);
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
    loin.revenir_dans_la_salle(garde, None, "f3", true).unwrap();
    deux_tours(&mut salle, &mut [&mut loin, &mut alice, &mut bob]);
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        assert_eq!(textes(s, &t), Some(vec!["secret".into()]), "{qui}");
    }
}
