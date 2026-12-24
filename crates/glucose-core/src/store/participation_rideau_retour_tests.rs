//! **Un rideau ouvert, et son propriétaire qui revient** : les scènes que la relecture du retour a trouvées. Chacune finit de
//! même : repris, il n'est plus chez personne d'autre ; ouvert, il a sa porte ; et aucun mot ne disparaît.

use super::partager_tests::{
    a_alice, a_qui, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, mots, nomme, ouvrir,
    textes,
};
use super::retour_tests::{ferme, rentrer, revenir_sans_passe};
use super::rideaux::poster_sauf;
use super::tests::Salle;
use super::*;
use crate::store::Ouverture;
use crate::types::Annotation;

/// Le texte de ce nœud, dans tout le document.
fn dit_ici(s: &Store, mot: &str) -> bool {
    format!("{:?}", s.project.boards).contains(mot)
}

fn dit_a_la_salle(salle: &Salle, mot: &str) -> bool {
    format!("{:?}", salle.lettres).contains(mot)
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

/// **1. Un rideau ouvert dans un rideau ouvert** : Alice reprend celui du dehors, loin de la salle ou non, et plus rien des deux
/// n'est chez Bob. `Ctrl+Z` ne rouvre que celui du dehors.
#[test]
fn retour_1_reprendre_reprend_aussi_le_rideau_du_dedans() {
    for loin in [true, false] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let la = nomme(&alice, &t);
        alice.add_annotation(&la, Annotation::membrane("m2", 0.0, 0.0, 200.0, 200.0));
        let dedans = alice.creer_un_rideau("m2", a_alice(), 2).unwrap();
        ecrire(&mut alice, &dedans, "au-fond");
        assert!(ouvrir(&mut alice, &dedans, Ouverture::Montre));
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(dit_ici(&bob, "au-fond"), "aveugle");
        let vu = salle.lettres.len();
        if loin {
            alice = ferme(&alice);
        }
        assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
        ecrire(&mut alice, &dedans, "seule");
        if loin {
            rentrer(&salle, &mut alice, vu, "a8");
        }
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert_eq!(bob.project.boards.len(), 1, "rien ne reste chez Bob");
        assert_eq!(textes(&alice, &dedans), mots(&["au-fond", "seule"]));
        rien_sans_porte(&alice, "Alice");
        if !loin {
            assert!(alice.undo() && alice.undo());
            deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
            assert_eq!(textes(&bob, &t), mots(&["ferme", "m2"]));
            assert_eq!(textes(&bob, &dedans), None);
        }
        assert!(!dit_a_la_salle(&salle, "seule"));
    }
}

/// **2. Bob revient, elle y a écrit entre-temps** : il a le rideau tel qu'elle l'a laissé, et il n'en renvoie rien.
#[test]
fn retour_2_le_rideau_d_un_autre_est_tel_que_dans_la_salle() {
    let (mut salle, mut alice, bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut bob = ferme(&bob);
    ecrire(&mut alice, &t, "depuis");
    alice.remove_annotations(&nomme(&alice, &t), &["ferme"]);
    echanger(&mut salle, &mut [&mut alice]);
    let lettres = salle.lettres.len();
    rentrer(&salle, &mut bob, vu, "k4");
    deux_tours(&mut salle, &mut [&mut bob, &mut alice]);
    assert_eq!(salle.lettres.len(), lettres, "rien n'est parti");
    assert_eq!(textes(&bob, &t), mots(&["depuis"]));
    assert_eq!(textes(&alice, &t), mots(&["depuis"]));
}

/// **3. Une lettre refusée retient la borne avant l'ouverture** : la reprise faite loin de la salle vaut quand même, et ce
/// qu'elle contient reste.
#[test]
fn retour_3_une_borne_basse_ne_defait_pas_la_reprise() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let borne = salle.lettres.len();
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let mut alice = ferme(&alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    ecrire(&mut alice, &t, "a-elle");
    rentrer(&salle, &mut alice, borne, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(bob.project.boards.len(), 1, "il est repris chez Bob");
    let la = textes(&alice, &t).expect("il est chez elle");
    assert_eq!(la, ["ferme", "a-elle"]);
    assert!(!dit_a_la_salle(&salle, "a-elle"));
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

/// **4. Même borne, et le rideau est resté ouvert** : ce qu'elle y a changé loin de la salle part, sans rien poser à côté.
#[test]
fn retour_4_une_borne_basse_ne_double_rien() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let borne = salle.lettres.len();
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let mut alice = ferme(&alice);
    alice.update_annotation(&nomme(&alice, &t), "ferme", |a| {
        *a = Annotation::text("ferme", 0.0, 0.0, "recrit");
    });
    rentrer(&salle, &mut alice, borne, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    for s in [&alice, &bob] {
        assert_eq!(textes(s, &t), mots(&["ferme"]));
        assert!(dit_ici(s, "recrit"));
    }
}

/// **6. Alice retire loin de la salle la membrane de son rideau ouvert** : elle part avec lui. Bob l'a déplacée : elle revient, et
/// son rideau avec elle, ouvert comme elle l'avait laissé. Retirée depuis son mobile, c'est pareil.
#[test]
fn retour_6_la_membrane_retiree_loin_de_la_salle_ne_laisse_pas_un_onglet() {
    for (deplacee, du_mobile) in [(false, false), (true, false), (false, true), (true, true)] {
        let cas = format!("déplacée {deplacee}, du mobile {du_mobile}");
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
        let main = alice.project.boards[0].id.clone();
        let mut mobile = salle.rejoindre("m2", true);
        mobile.proprietaire = Some("Alice".into());
        let vu = salle.lettres.len();
        let loin = if du_mobile { &mut mobile } else { &mut alice };
        *loin = ferme(loin);
        loin.en_l_emportant(|s| s.remove_annotations(&main, &["m"]));
        assert_eq!(loin.project.boards.len(), 1, "{cas}");
        if deplacee {
            bob.update_annotation(&main, "m", |a| a.translate(40.0, 0.0));
        }
        salle.poster(&mut bob);
        rentrer(&salle, loin, vu, "a8");
        // Retirée du mobile, Alice garde son rideau, fermé.
        let ouvert = deplacee.then_some(Ouverture::Montre);
        deux_tours(&mut salle, &mut [&mut alice, &mut mobile, &mut bob]);
        for (s, qui) in [(&alice, "Alice"), (&bob, "Bob"), (&mobile, "Mobile")] {
            rien_sans_porte(s, &format!("{qui}, {cas}"));
            if qui != "Alice" {
                assert_eq!(textes(s, &t).is_some(), deplacee, "{qui}, {cas}");
            }
        }
        let attendu = ouvert.or(du_mobile.then_some(Ouverture::MoiSeul));
        assert_eq!(a_qui(&alice, &t), attendu, "{cas}");
    }
}

/// **7. L'ouverture est partie, et le courant a coupé avant qu'elle ne soit dans le fichier** : rien ne se perd, personne n'a
/// repris ce rideau, il reste ouvert. Alice le voit deux fois, l'un fermé, l'autre ouvert ; les deux ont une porte.
#[test]
fn retour_7_une_ouverture_pas_ecrite_n_est_pas_une_reprise() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let vu = salle.lettres.len();
    let avant = ferme(&alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let mut alice = avant;
    ecrire(&mut alice, &t, "seule");
    rentrer(&salle, &mut alice, vu, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), mots(&["ferme"]));
    assert_eq!(textes(&alice, &t), mots(&["ferme", "seule"]));
    assert_eq!(alice.rideaux_de("m").len(), 2);
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        rien_sans_porte(s, qui);
    }
    assert!(!dit_a_la_salle(&salle, "seule"));
}

/// **7 bis. Une vieille copie du fichier, dans une salle qu'elle ne reconnaît pas** : en revenant, elle ne ferme pas ce qu'Alice
/// a rouvert depuis.
#[test]
fn retour_7_bis_une_vieille_copie_garde_la_reouverture() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let mut loin = ferme(&alice);
    assert!(ouvrir(&mut loin, &t, Ouverture::MoiSeul));
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    revenir_sans_passe(&salle, &mut loin, "f3");
    deux_tours(&mut salle, &mut [&mut loin, &mut alice, &mut bob]);
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        assert_eq!(textes(s, &t), mots(&["ferme"]), "{qui}");
    }
}

/// **8. Le canevas partagé dans une salle neuve** : le rideau qu'elle avait ouvert à d'autres ne l'est pas à ceux-ci.
#[test]
fn retour_8_une_salle_neuve_ne_recoit_pas_le_rideau_ouvert_dans_une_autre() {
    let (_, alice, _, t) = avec_un_rideau_partage();
    let mut alice = ferme(&alice);
    assert!(alice.partager_ce_canevas("a9"));
    let mut salle = Salle::default();
    salle.poster(&mut alice);
    let eve = salle.rejoindre("e1", true);
    assert_eq!(eve.project.boards.len(), 1);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(alice.rideaux_refermes, 1, "elle le dit");
}
