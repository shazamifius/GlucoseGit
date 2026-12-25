//! **Les trous que la seconde relecture du retour a lus**, chacun joué. Ils disent ce qui doit rester vrai, sans rien savoir du
//! remède : un mot écrit ne disparaît pas, un rideau repris ou retiré ne se rouvre pas de lui-même.

use super::partager_tests::{
    a_alice, a_qui, avec_un_rideau, avec_un_rideau_partage, dedans, ecrire, nomme, ouvrir,
    reprendre_sans_reponse, textes,
};
use super::retour_tests::{ferme, rentrer, revenir};
use super::rideau_retour::{deux_tours, dit_a_la_salle, dit_ici, rien_sans_porte};
use super::tests::Salle;
use super::*;
use crate::store::{Ouverture, Reponses};
use crate::types::Annotation;

fn titrer(s: &mut Store, titre: &str) {
    let main = s.project.boards[0].id.clone();
    s.update_annotation(&main, "m", |a| {
        if let Annotation::Membrane { text, .. } = a {
            *text = Some(titre.into());
        }
    });
}

/// **1. Bob a changé loin de la salle le titre de la membrane où vit le rideau d'Alice**, elle aussi : ce qu'il a écrit d'autre
/// arrive quand même chez elle, et le rideau n'a qu'une porte.
#[test]
fn trou_1_un_titre_croise_n_ecarte_pas_tout_le_retour() {
    let (mut salle, mut alice, bob, _) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut bob = ferme(&bob);
    let main = bob.project.boards[0].id.clone();
    titrer(&mut bob, "de Bob");
    ecrire(&mut bob, &main, "ecrit-loin");
    titrer(&mut alice, "d'Alice");
    salle.poster(&mut alice);
    revenir(&salle, &mut bob, vu, "k4");
    deux_tours(&mut salle, &mut [&mut bob, &mut alice]);
    assert!(dit_ici(&alice, "ecrit-loin"), "Alice ne l'a jamais reçu");
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        let portes = (s.project.boards.iter().flat_map(|b| &b.annotations))
            .filter(|a| !crate::store::rideau_ouvert::fiches_de(a).is_empty());
        assert_eq!(portes.count(), 1, "{qui} : une porte, une seule");
    }
}

/// **2. Un rideau né dans un onglet que le passé commun n'a pas, repris, et la réponse perdue** : après le retour, il est repris, ou
/// peut l'être.
#[test]
fn trou_2_une_reprise_sans_reponse_reste_possible() {
    let (mut salle, mut alice, mut bob, _) = avec_un_rideau();
    let borne = salle.lettres.len();
    let onglet = alice.add_board("Neuf");
    alice.add_annotation(&onglet, Annotation::membrane("m9", 0.0, 0.0, 300.0, 300.0));
    let t = alice.creer_un_rideau("m9", a_alice(), 2).unwrap();
    ecrire(&mut alice, &t, "dedans");
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&bob, "dedans"), "aveugle");
    let mut alice = reprendre_sans_reponse(&mut salle, &mut alice, &t);
    revenir(&salle, &mut alice, borne, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    if a_qui(&alice, &t) != Some(Ouverture::MoiSeul) {
        ouvrir(&mut alice, &t, Ouverture::MoiSeul);
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    }
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::MoiSeul));
    assert!(!dit_ici(&bob, "dedans"), "il est encore chez Bob");
}

/// **3. Repris, la réponse perdue, revenu, écrit** : `Ctrl+Z` n'efface pas ce qui a été écrit fermé, et ne l'envoie pas.
#[test]
fn trou_3_annuler_apres_le_retour_garde_ce_qui_est_ecrit_ferme() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let main = alice.project.boards[0].id.clone();
    let mut alice = reprendre_sans_reponse(&mut salle, &mut alice, &t);
    rentrer(&salle, &mut alice, vu, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    ecrire(&mut alice, &t, "seule");
    ecrire(&mut alice, &main, "ailleurs");
    assert!(dit_ici(&alice, "seule"), "aveugle");
    alice.undo();
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&alice, "seule"), "Ctrl+Z l'a effacé");
    assert!(!dit_a_la_salle(&salle, "seule"));
}

/// **4. Repris, puis retiré avec sa membrane** : `Ctrl+Z` ne le rouvre à personne. Tant que sa reprise attend, il ne se retire
/// pas.
#[test]
fn trou_4_annuler_ne_rouvre_pas_un_rideau_repris_puis_retire() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    let main = alice.project.boards[0].id.clone();
    assert!(ouvrir(&mut alice, &t, Ouverture::MoiSeul));
    alice.remove_annotations(&main, &["m"]);
    assert!(textes(&alice, &t).is_some(), "il attend");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    alice.remove_annotations(&main, &["m"]);
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(textes(&alice, &t), None);
    assert!(alice.undo());
    assert!(textes(&alice, &t).is_some(), "il est revenu à elle");
    loop {
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert_eq!(textes(&bob, &t), None, "Ctrl+Z l'a rouvert à Bob");
        if !alice.undo() {
            break;
        }
    }
}

/// **5. Une borne basse, et le rideau retiré loin de la salle avec sa membrane** : il ne revient pas.
#[test]
fn trou_5_une_borne_basse_ne_ramene_pas_un_rideau_retire() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let borne = salle.lettres.len();
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let mut alice = ferme(&alice);
    let main = alice.project.boards[0].id.clone();
    alice.en_l_emportant(|s| s.remove_annotations(&main, &["m"]));
    assert_eq!(textes(&alice, &t), None, "aveugle");
    revenir(&salle, &mut alice, borne, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    for (s, qui) in [(&alice, "Alice"), (&bob, "Bob")] {
        assert_eq!(textes(s, &t), None, "{qui} l'a encore : {}", nomme(s, &t));
        rien_sans_porte(s, qui);
    }
}

/// **Un onglet créé puis défait par la Time Machine, pas encore parti, quand la lettre d'un autre arrive** : il ne revient pas.
#[test]
fn onglet_defait_avant_de_partir_ne_revient_pas() {
    for avec_note in [false, true] {
        for (retirer, deux) in [(false, false), (true, false), (true, true)] {
            let (mut salle, mut alice, mut bob) = super::tests::depart();
            let main = alice.project.boards[0].id.clone();
            let avant = alice.project.clone();
            let onglet = alice.add_board("Neuf");
            if avec_note {
                alice.add_annotation(&onglet, Annotation::text("n", 0.0, 0.0, "n"));
            }
            if deux {
                alice.partager_les_gestes();
            }
            match retirer {
                true => assert!(alice.try_remove_board(&onglet).is_ok()),
                false => super::rideau_scenes::remonter(&mut alice, &avant),
            }
            ecrire(&mut bob, &main, "de-bob");
            salle.poster(&mut bob);
            salle.livrer(&mut alice);
            let cas = format!("note {avec_note}, retirer {retirer}, deux {deux}");
            assert_eq!(
                alice.project.boards.len(),
                1,
                "{cas} : après la lettre de Bob"
            );
            deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
            assert_eq!(alice.project.boards.len(), 1, "{cas} : à la fin");
            assert_eq!(bob.project.boards.len(), 1, "{cas} : chez Bob");
        }
    }
}

/// **Remonter le temps rend un rideau fermé et retire un onglet, dans le même geste** : la lettre d'un autre arrive avant que
/// ce geste ne parte, et l'onglet ne revient pas.
#[test]
fn onglet_retire_du_geste_qui_rend_un_rideau_ne_revient_pas() {
    for parti in [false, true] {
        let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
        let main = alice.project.boards[0].id.clone();
        let avant = alice.project.clone();
        let onglet = alice.add_board("Neuf");
        alice.en_l_emportant(|s| s.remove_annotations(&main, &["m"]));
        if parti {
            alice.partager_les_gestes();
        }
        super::rideau_scenes::remonter(&mut alice, &avant);
        assert!(textes(&alice, &t).is_some(), "aveugle : le rideau revient");
        ecrire(&mut bob, &main, "de-bob");
        salle.poster(&mut bob);
        salle.livrer(&mut alice);
        let la = |s: &Store| s.project.boards.iter().any(|b| b.id == onglet);
        assert!(!la(&alice), "parti {parti} : après la lettre de Bob");
        deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
        assert!(!la(&alice) && !la(&bob), "parti {parti} : à la fin");
        assert!(dit_ici(&alice, "ferme"), "le rideau garde ses mots");
    }
}

/// **Un dossier de tous, glissé dans un rideau fermé avant que sa naissance ne revienne** : la lettre d'un autre arrive, et il
/// ne reste pas aussi, sous son premier nom, chez celle qui l'a glissé.
#[test]
fn un_dossier_neuf_glisse_dans_un_rideau_ne_se_double_pas() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let main = alice.project.boards[0].id.clone();
    let mut porte = crate::types::CanvasFolder::new("d", "Dossier", "");
    porte.x = 900.0;
    alice.create_folder(&main, porte);
    let dossier = alice.project.boards[0].folders[0].clone();
    alice.partager_les_gestes();
    let rideau = nomme(&alice, &t);
    let mut glisse = alice.project.clone();
    glisse.boards[0].folders.clear();
    let la = glisse.boards.iter_mut().find(|b| b.id == rideau).unwrap();
    la.folders.push(dossier.clone());
    super::rideau_scenes::remonter(&mut alice, &glisse);
    ecrire(&mut bob, &main, "de-bob");
    salle.poster(&mut bob);
    salle.livrer(&mut alice);
    assert!(!dedans(&alice, &t).is_empty(), "aveugle");
    let ancien = |s: &Store| (s.project.boards.iter()).any(|b| b.id == dossier.child_board_id);
    assert!(!ancien(&alice), "il est resté sous son premier nom");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(!ancien(&alice) && !ancien(&bob));
}

/// Un onglet d'Alice, et son rideau fermé dedans, connus de tous ; et un troisième appareil, à `qui`.
fn un_rideau_dans_un_onglet(qui: &str) -> (Salle, [Store; 3], String, String) {
    let (mut salle, mut alice, mut bob, _) = avec_un_rideau();
    let mut autre = salle.rejoindre("m0", true);
    autre.proprietaire = Some(qui.into());
    let onglet = alice.add_board("Neuf");
    alice.add_annotation(&onglet, Annotation::membrane("m9", 0.0, 0.0, 300.0, 300.0));
    let t = alice.creer_un_rideau("m9", a_alice(), 2).unwrap();
    ecrire(&mut alice, &t, "dedans");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob, &mut autre]);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    (salle, [alice, bob, autre], onglet, t)
}

/// **Un autre a retiré, sans le savoir, l'onglet où un rideau venait de s'ouvrir**, sa lettre s'est perdue, et il a fermé
/// Glucose : ce qu'il renvoie en revenant se lit chez tous, et le rideau garde une porte. À la même personne, ou non.
#[test]
fn onglet_retire_sans_savoir_qu_un_rideau_s_y_ouvrait() {
    for proprietaire in ["Alice", "Carole"] {
        let (mut salle, [mut alice, mut bob, mut autre], onglet, _) =
            un_rideau_dans_un_onglet(proprietaire);
        autre.try_remove_board(&onglet).expect("il en reste un");
        autre.partager_les_gestes();
        assert_eq!(autre.prendre_les_sortants().len(), 1, "elle se perd");
        salle.poster(&mut alice);
        salle.livrer(&mut autre);
        assert!(dit_ici(&autre, "dedans"), "aveugle");
        let vu = salle.lettres.len();
        let mut autre = ferme(&autre);
        revenir(&salle, &mut autre, vu, "m5");
        deux_tours(&mut salle, &mut [&mut alice, &mut bob, &mut autre]);
        for (s, qui) in [(&alice, "Alice"), (&bob, "Bob"), (&autre, proprietaire)] {
            assert!(dit_ici(s, "dedans"), "{qui} : le rideau reste");
            assert!(!s.project.boards.iter().any(|b| b.id == onglet), "{qui}");
            rien_sans_porte(s, qui);
        }
    }
}

/// **Le même propriétaire retire l'onglet et le rideau qui s'y ouvre**, d'un autre appareil : sa lettre se lit, et tous le perdent.
#[test]
fn onglet_retire_avec_le_rideau_ouvert_dedans() {
    let (mut salle, [mut alice, mut bob, mut autre], onglet, t) = un_rideau_dans_un_onglet("Alice");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob, &mut autre]);
    assert!(dit_ici(&autre, "dedans"), "aveugle");
    autre.en_l_emportant(|s| s.try_remove_board(&onglet).expect("il en reste un"));
    assert!(!dit_ici(&autre, "dedans"), "aveugle : il l'emporte");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob, &mut autre]);
    for (s, qui) in [(&bob, "Bob"), (&autre, "l'autre")] {
        assert_eq!(textes(s, &t), None, "{qui} l'a encore");
        rien_sans_porte(s, qui);
    }
    assert!(
        dit_ici(&alice, "dedans"),
        "chez elle, il se ferme avec ses mots"
    );
}

/// **Bob partage sa copie du canevas dans une salle neuve** : ce qu'Alice n'avait ouvert qu'aux siens n'y part pas. Bob garde
/// ce qu'il lisait, et de retour dans la première salle, il lit Alice comme avant.
#[test]
fn une_copie_repartagee_n_emmene_pas_le_rideau_d_un_autre() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    ecrire(&mut alice, &t, "aux-siens");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&bob, "aux-siens"), "aveugle");
    let vu = salle.lettres.len();
    let mut copie = ferme(&bob);
    assert!(copie.partager_ce_canevas("b9"));
    assert_eq!(copie.rideaux_laisses, ["Alice"], "il le dit");
    copie.relier_a_la_salle(true);
    let mut neuve = Salle::default();
    neuve.poster(&mut copie);
    neuve.livrer(&mut copie);
    let carole = neuve.rejoindre("c1", true);
    assert!(!dit_a_la_salle(&neuve, "aux-siens"), "il est parti");
    assert!(!dit_ici(&carole, "aux-siens"));
    rien_sans_porte(&carole, "Carole");
    assert!(dit_ici(&copie, "aux-siens"), "Bob le lisait, et l'a perdu");
    rien_sans_porte(&copie, "Bob");
    let main = copie.project.boards[0].id.clone();
    ecrire(&mut copie, &main, "ecrit-ailleurs");
    let mut bob = ferme(&copie);
    revenir(&salle, &mut bob, vu, "k8");
    ecrire(&mut alice, &t, "ensuite");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(dit_ici(&bob, "ensuite"), "il ne lit plus Alice");
    assert!(dit_ici(&alice, "aux-siens"));
    // Le nom fermé qu'il en gardait n'est pas une reprise à lui : rien n'est écarté, et le rideau d'Alice reste ouvert.
    assert!(dit_ici(&alice, "ecrit-ailleurs"), "sa lettre est écartée");
    assert_eq!(a_qui(&alice, &t), Some(Ouverture::Montre));
    // La copie qu'il a gardée se montre à côté, fermée : ce qu'il y écrirait ne doit pas se cacher (🐞 315).
    let montres = bob.rideaux_montrables("m").into_iter();
    let siens = montres.map(|c| bob.mon_rideau(c.board_id.as_deref().unwrap()));
    let siens: Vec<_> = siens.collect();
    assert_eq!(siens.len(), 2, "{siens:?}");
    assert!(siens.contains(&None) && siens.contains(&Some(Ouverture::MoiSeul)));
    assert!(!dit_a_la_salle(&salle, "ici-"));
    rien_sans_porte(&bob, "Bob revenu");
}

/// **Un document abîmé, où deux nœuds portent le même nom, et un rideau qui doit revenir** : le retour finit.
#[test]
fn un_document_abime_revient_sans_tourner_en_rond() {
    let (mut salle, mut alice, bob, t) = avec_un_rideau_partage();
    let vu = salle.lettres.len();
    let mut bob = ferme(&bob);
    let main = bob.project.boards[0].id.clone();
    let double = bob.project.boards[0].images[0].clone();
    bob.project.boards[0].images.push(double);
    bob.project.boards.retain(|b| b.id == main);
    titrer(&mut alice, "d'Alice");
    salle.poster(&mut alice);
    revenir(&salle, &mut bob, vu, "k4");
    assert!(textes(&alice, &t).is_some());
}

/// **Deux rideaux de même origine** : l'ouverture est partie, le courant a coupé avant qu'elle ne soit dans le fichier. Ce
/// qu'Alice défait dans l'un ne va jamais dans l'autre, que Bob lit.
#[test]
fn trou_24_un_pas_ecrit_dans_l_un_ne_va_pas_dans_l_autre() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau();
    let vu = salle.lettres.len();
    let avant = ferme(&alice);
    assert!(ouvrir(&mut alice, &t, Ouverture::Montre));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let mut alice = avant;
    ecrire(&mut alice, &t, "seule");
    rentrer(&salle, &mut alice, vu, "a8");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert_eq!(alice.rideaux_de("m").len(), 2, "aveugle : un seul rideau");
    alice.remove_annotations(&t, &["seule"]);
    // Ouvert puis repris, celui-là revient sous un nom neuf : celui où le pas s'est écrit n'est plus à personne.
    let ouvert = alice.ouvrir_mon_rideau(&t).expect("il s'ouvre");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(alice.reprendre_mon_rideau(&ouvert));
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    let noms = |s: &Store| {
        s.project
            .boards
            .iter()
            .map(|b| b.id.clone())
            .collect::<Vec<_>>()
    };
    assert!(
        !noms(&alice).contains(&t) && !noms(&alice).contains(&ouvert),
        "aveugle"
    );
    assert!(!dit_a_la_salle(&salle, "seule"), "aveugle");
    alice.undo();
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    assert!(!dit_a_la_salle(&salle, "seule"), "le mot est parti");
}

/// **Un document ajouté, où un rideau est ouvert** : ouvert aux siens d'alors, il ne l'est pas à cette salle-ci. Il entre
/// fermé, chez qui l'avait ouvert comme chez qui le lisait.
#[test]
fn trou_24_un_document_ajoute_n_apporte_aucun_rideau_ouvert() {
    let (mut salle, mut alice, mut bob, t) = avec_un_rideau_partage();
    ecrire(&mut alice, &t, "aux-siens");
    deux_tours(&mut salle, &mut [&mut alice, &mut bob]);
    for doc in [ferme(&alice).project, ferme(&bob).project] {
        let (mut autre, mut alice, mut carole, _) = avec_un_rideau();
        (alice.importer_un_document(doc, "ajouté", &Reponses::default(), |_| {}))
            .expect("aucun domaine à trancher");
        deux_tours(&mut autre, &mut [&mut alice, &mut carole]);
        assert!(dit_ici(&alice, "aux-siens"), "il ne se perd pas");
        assert!(!dit_a_la_salle(&autre, "aux-siens"), "il est parti");
        assert!(!dit_ici(&carole, "aux-siens"));
    }
}
