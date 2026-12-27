//! 🐞 412 : l'onglet où j'écrivais, supprimé par un autre, se dit, une fois ; et ses mots sont dans la Time Machine.

use super::OngletPerdu;
use crate::store::participation::tests::{depart, Salle};
use crate::store::Store;
use crate::types::Annotation;

/// Alice et Bob voient l'onglet « idées », un dossier « plus loin » dedans, et la note « n » dans le tableau `ou`.
fn deux_etages(dans_le_dossier: bool) -> (Salle, Store, Store, [String; 2], String) {
    let (mut salle, mut alice, mut bob) = depart();
    let onglet = alice.add_board("idées");
    alice.add_annotation(&onglet, Annotation::text("autre", 0.0, 900.0, "autre"));
    (alice.ranger_dans_un_dossier_neuf(&onglet, "plus loin", &["autre"])).expect("rangée");
    let ici = alice
        .project
        .boards
        .iter()
        .find(|b| b.id == onglet)
        .unwrap();
    let dossier = ici.folders[0].child_board_id.clone();
    let ou = if dans_le_dossier { &dossier } else { &onglet };
    alice.add_annotation(ou, Annotation::text("n", 0.0, 0.0, "avant"));
    for _ in 0..2 {
        echanger(&mut salle, &mut alice, &mut bob);
    }
    let ou = ou.clone();
    (salle, alice, bob, [onglet, dossier], ou)
}

fn echanger(salle: &mut Salle, alice: &mut Store, bob: &mut Store) {
    salle.poster(alice);
    salle.poster(bob);
    salle.livrer(alice);
    salle.livrer(bob);
}

fn perdus(s: &mut Store) -> Vec<OngletPerdu> {
    std::mem::take(&mut s.partage.as_mut().unwrap().onglets_perdus)
}

/// **Supprimé sans que l'autre ait lu mes mots**, dans les deux ordres, que j'écrive dans l'onglet ou dans un de ses dossiers.
#[test]
fn onglet_412_supprime_sans_etre_lu_cela_se_dit_une_fois() {
    for (bob_d_abord, dedans) in [(true, false), (false, false), (true, true), (false, true)] {
        let (mut salle, mut alice, mut bob, [onglet, _], ou) = deux_etages(dedans);
        alice.ecrire_le_texte(&ou, "n", "mes mots");
        bob.try_remove_board(&onglet).expect("supprimé");
        if bob_d_abord {
            salle.poster(&mut bob);
        }
        for _ in 0..3 {
            echanger(&mut salle, &mut alice, &mut bob);
        }
        for s in [&alice, &bob] {
            assert!(
                s.project.boards.iter().all(|b| b.id != onglet),
                "il ne revient pas"
            );
        }
        let dit = perdus(&mut alice);
        assert!(
            matches!(&dit[..], [p] if p.id == onglet && p.nom == "idées" && !p.dossier),
            "{bob_d_abord}, {dedans} : {dit:?}"
        );
        assert!(perdus(&mut bob).is_empty());
    }
}

/// **Le dossier seul supprimé** : c'est lui qui se nomme, pas l'onglet.
#[test]
fn onglet_412_un_dossier_se_nomme_lui_meme() {
    let (mut salle, mut alice, mut bob, [onglet, dossier], ou) = deux_etages(true);
    alice.ecrire_le_texte(&ou, "n", "mes mots");
    let ici = bob.project.boards.iter().find(|b| b.id == onglet).unwrap();
    let id = ici.folders[0].id.clone();
    bob.remove_folders(&onglet, &[&id]);
    for _ in 0..3 {
        echanger(&mut salle, &mut alice, &mut bob);
    }
    assert!(alice.project.boards.iter().all(|b| b.id != dossier));
    let dit = perdus(&mut alice);
    assert!(
        matches!(&dit[..], [p] if p.nom == "plus loin" && p.dossier),
        "{dit:?}"
    );
}

/// **Lu, puis supprimé** : il savait ce qu'il faisait, rien ne se dit. Un nœud seulement déplacé non plus.
#[test]
fn onglet_412_lu_ou_deplace_rien_ne_se_dit() {
    let (mut salle, mut alice, mut bob, [onglet, _], ou) = deux_etages(false);
    alice.ecrire_le_texte(&ou, "n", "mes mots");
    for _ in 0..2 {
        echanger(&mut salle, &mut alice, &mut bob);
    }
    alice.update_annotation(&ou, "n", |a| a.translate(90.0, 0.0));
    bob.try_remove_board(&onglet).expect("supprimé");
    for _ in 0..3 {
        echanger(&mut salle, &mut alice, &mut bob);
    }
    assert!(alice.project.boards.iter().all(|b| b.id != onglet));
    assert_eq!(perdus(&mut alice), []);
}

/// **Deux dossiers qui se contiennent l'un l'autre** : supprimés ensemble, l'appareil ne tourne pas sans fin.
#[test]
fn onglet_412_deux_dossiers_l_un_dans_l_autre_ne_le_figent_pas() {
    use crate::store::journal::partage::{EditionPartagee, GestePartage};
    use crate::store::journal::{Edit, Main, Slot};
    let (_, mut alice, _, [onglet, dossier], ou) = deux_etages(false);
    alice.ecrire_le_texte(&ou, "n", "mes mots");
    let mut projet = alice.project.clone();
    let tableau = |p: &crate::types::Project, id: &str| {
        p.boards.iter().position(|b| b.id == id).expect("il y est")
    };
    let (ici, la) = (tableau(&projet, &onglet), tableau(&projet, &dossier));
    let mut retour = projet.boards[ici].folders[0].clone();
    retour.child_board_id.clone_from(&onglet);
    projet.boards[la].folders.push(retour);
    let retire = |rang: usize| {
        let mut vu = projet.boards[rang].clone();
        vu.annotations.clear();
        EditionPartagee::Telle(Edit::Board {
            slot: Slot::removed(rang, vu),
        })
    };
    let geste = GestePartage {
        editions: vec![retire(ici), retire(la)],
    };
    let bob = Main::Participant {
        marque: "bob".into(),
        nom: "Bob".into(),
    };
    let p = alice.partage.as_mut().expect("en salle");
    p.perdre_des_onglets(&geste, &bob, &projet);
    assert_eq!(perdus(&mut alice).len(), 1);
}
