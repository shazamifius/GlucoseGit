//! **PARTAGE-4 relu en adversaire** : chaque scène où ce que quelqu'un a écrit dans un rideau pouvait se perdre, ou se
//! montrer à qui ne devait pas le lire.

use super::partager_tests::{
    a_qui, avec_un_rideau, avec_un_rideau_partage, echanger, ecrire, jusqu_au_bout, mots, nomme,
    ouvrir, repris, textes,
};
use super::retour_tests::{ferme, rentrer};
use super::tests::Salle;
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::journal::fusion_projet::fondre_le_document;
use crate::store::journal::Transaction;
use crate::store::Ouverture;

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

/// **Alice remonte à un moment d'avant l'ouverture** : son rideau reste ouvert, tel qu'aujourd'hui. Ce qui a été écrit fermé ne
/// se montre pas ; le reprendre est à elle.
#[test]
fn scene_3_remonter_avant_l_ouverture_ne_montre_rien_d_alors() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    ecrire(&mut alice, &t, "secret");
    let avant = alice.project.clone();
    alice.remove_annotations(&nomme(&alice, &t), &["secret"]);
    ouvrir(&mut alice, &t, Ouverture::Montre);
    ecrire(&mut alice, &t, "ouvert");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    remonter(&mut alice, &avant);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    for s in [&alice, &bob] {
        assert_eq!(textes(s, &t), mots(&["ferme", "ouvert"]));
    }
    assert!(!dit(&salle, "secret"));
}

/// **Alice supprime la membrane et son rideau ouvert, puis remonte au temps où il l'était** : il revient fermé, à elle seule.
#[test]
fn scene_3_ter_un_rideau_supprime_revient_ferme() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let (avant, main) = (alice.project.clone(), alice.project.boards[0].id.clone());
    alice.remove_annotations(&main, &["m"]);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    rien_chez(&bob, &t);
    remonter(&mut alice, &avant);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(textes(&alice, &t), mots(&["ferme"]));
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
    assert_eq!(textes(&alice, &t), mots(&["ferme", "a-elle"]));
    rien_chez(&bob, &t);
    assert!(!dit(&salle, "a-elle"));
}

/// **Le rideau ne se reprend et ne se rouvre que là où il a été ouvert**, `Ctrl+Z` compris ; rouvert, il revient partout, entier.
#[test]
fn scene_5_un_rideau_ne_se_reprend_et_ne_se_rouvre_que_la_ou_il_a_ete_ouvert() {
    let (mut salle, mut mobile, mut bob, t) = avec_un_rideau_partage();
    let mut fixe = salle.rejoindre("f2", true);
    fixe.proprietaire = Some("Alice".into());
    assert_eq!(a_qui(&fixe, &t), None);
    assert!(!ouvrir(&mut fixe, &t, Ouverture::MoiSeul));
    ouvrir(&mut mobile, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut mobile, &mut bob, &mut fixe]);
    rien_chez(&bob, &t);
    rien_chez(&fixe, &t);
    ecrire(&mut mobile, &t, "du-mobile");
    assert!(!ouvrir(&mut fixe, &t, Ouverture::Montre));
    jusqu_au_bout(&mut fixe, Store::undo, |_| ());
    echanger(&mut salle, &mut [&mut fixe, &mut mobile, &mut bob]);
    assert!(!dit(&salle, "du-mobile"), "personne ne l'a montré");
    assert!(ouvrir(&mut mobile, &t, Ouverture::Montre));
    echanger(&mut salle, &mut [&mut mobile, &mut fixe, &mut bob]);
    for s in [&mobile, &fixe, &bob] {
        assert_eq!(textes(s, &t), mots(&["ferme", "du-mobile"]));
        assert_eq!(s.rideaux_de("m").len(), 1);
    }
}

/// **Bob remonte à un moment où le rideau ouvert d'Alice disait autre chose** : le reste revient, le rideau d'Alice est tel
/// qu'aujourd'hui, et sa lettre n'en dit rien. De même s'il n'était pas encore là.
#[test]
fn scene_11_remonter_a_travers_le_rideau_d_un_autre_n_y_touche_pas() {
    for deja_ouvert in [true, false] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
        let mut avant = bob.project.clone();
        ouvrir(&mut alice, &t, Ouverture::Montre);
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        if deja_ouvert {
            avant = bob.project.clone();
        }
        ecrire(&mut alice, &t, "depuis");
        let main = bob.project.boards[0].id.clone();
        ecrire(&mut bob, &main, "au-tableau");
        echanger(&mut salle, &mut [&mut alice, &mut bob]);
        remonter(&mut bob, &avant);
        assert!(!textes(&bob, &main).unwrap().contains(&"au-tableau".into()));
        assert!(bob.rideau_refuse.is_none());
        echanger(&mut salle, &mut [&mut bob, &mut alice]);
        for s in [&alice, &bob] {
            assert_eq!(textes(s, &t), mots(&["ferme", "depuis"]));
            assert_eq!(textes(s, &main), textes(&bob, &main));
            assert_eq!(s.rideaux_montrables("m").len(), 1);
        }
    }
}

/// **Alice défait tout, puis refait tout** : `Ctrl+Z` demande la reprise et attend qu'elle soit reçue ; le rideau disparaît
/// ensuite avec sa création, et revient à elle seule. Refaire ne le rouvre pas.
#[test]
fn scene_7_tout_defaire_puis_tout_refaire() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    ecrire(&mut alice, &t, "ouvert");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    jusqu_au_bout(&mut alice, Store::undo, |_| ());
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre), "elle attend");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    jusqu_au_bout(&mut alice, Store::undo, |_| ());
    assert_eq!(textes(&alice, &t), None);
    assert_eq!(alice.onglets().count(), 1, "aucun tableau n'en reste");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    rien_chez(&bob, &t);
    jusqu_au_bout(&mut alice, Store::redo, |alice| {
        echanger(&mut salle, &mut [alice, &mut bob]);
    });
    assert_eq!(textes(&alice, &t), mots(&["ferme", "ouvert"]));
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert_eq!(alice.rideaux_de("m").len(), 1);
    rien_chez(&bob, &t);
}

/// **Bob revient sans passé commun** : le rideau repris ne revient chez personne.
#[test]
fn scene_8_revenir_sans_passe_ne_rouvre_rien() {
    let (mut salle, mut alice, bob, t) = avec_un_rideau_partage();
    let mut bob = ferme(&bob);
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice]);
    super::retour_tests::revenir_sans_passe(&salle, &mut bob, "k7");
    assert_eq!(repris(&mut bob), ["Alice"]);
    for _ in 0..2 {
        echanger(&mut salle, &mut [&mut bob, &mut alice]);
    }
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    rien_chez(&bob, &t);
}

/// **Alice change de nom après avoir repris** : il est toujours à elle.
#[test]
fn scene_10_changer_de_nom_ne_perd_pas_le_rideau_repris() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    ouvrir(&mut alice, &t, Ouverture::MoiSeul);
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    let neuf = CurtainOwner {
        id: "Alix".into(),
        name: "Alix".into(),
        color: "#ff0000".into(),
    };
    alice.changer_le_proprietaire("Alice", &neuf);
    alice.proprietaire = Some("Alix".into());
    ecrire(&mut alice, &t, "a-elle");
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&alice, &t), mots(&["ferme", "a-elle"]));
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    rien_chez(&bob, &t);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    echanger(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&bob, &t), mots(&["ferme", "a-elle"]));
}

/// **Alice change de nom sur son mobile** : le rideau que son fixe a ouvert garde le nom du fixe, et le reste change.
#[test]
fn scene_10_quater_changer_de_nom_ne_touche_pas_le_rideau_d_un_autre_appareil() {
    let (mut salle, mut fixe, _, t) = avec_un_rideau_partage();
    let mut mobile = salle.rejoindre("f2", true);
    mobile.proprietaire = Some("Alice".into());
    mobile
        .creer_un_rideau("m", super::partager_tests::a_alice(), 2)
        .unwrap();
    let neuf = CurtainOwner {
        id: "Alix".into(),
        name: "Alix".into(),
        color: "#ff0000".into(),
    };
    assert_eq!(mobile.changer_le_proprietaire("Alice", &neuf), 1);
    mobile.proprietaire = Some("Alix".into());
    assert!(mobile.rideau_refuse.is_none());
    echanger(&mut salle, &mut [&mut mobile, &mut fixe]);
    let nom = |s: &Store| s.fiche_du_rideau(&nomme(s, &t)).unwrap().owner_name.clone();
    assert_eq!((nom(&mobile), nom(&fixe)), ("Alice".into(), "Alice".into()));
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
        assert_eq!(textes(&alice, &t), mots(&["ferme", "a-elle"]), "{cas}");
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
        assert!(ouvrir(&mut alice, &t, Ouverture::Montre), "{cas}");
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
    assert_eq!(textes(&alice, &t), mots(&["ferme"]));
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
        assert_eq!(textes(s, &t), mots(&["ferme"]));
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
        assert_eq!(la, ["a-moi", "encore-a-moi", "ferme"]);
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
    assert_eq!(textes(&bob, &t), mots(&["ferme", "d-alix"]));
    assert_eq!(bob.montre_par_un_autre(&nomme(&bob, &t)), Some("Alix"));
}
