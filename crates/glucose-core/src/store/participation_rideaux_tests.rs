//! **PARTAGE-3 — un rideau personnel reste ici** (🐞 137, fiche 374) : Alice crée un rideau dans
//! un canevas partagé et y écrit ; rien de son contenu ne part, Bob ne reçoit que la fiche du
//! rideau, et `Ctrl+Z` défait chez Alice ce qu'elle y a fait.

use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::CurtainOwner;
use crate::store::journal::partage::EditionPartagee;
use crate::store::journal::partage::GestePartage;
use crate::store::journal::{Edit, Slot};
use crate::store::CeQueLaSalleGarde;
use crate::types::{Annotation, Board, CanvasFolder};

fn alice_proprietaire() -> CurtainOwner {
    CurtainOwner {
        id: "Alice".into(),
        name: "Alice".into(),
        color: "#ff0000".into(),
    }
}

/// Les éditions de toutes les lettres que la salle garde, à partir de la `depuis`-ième.
fn editions(salle: &Salle, depuis: usize) -> Vec<EditionPartagee> {
    (salle.lettres[depuis..].iter())
        .filter_map(|(_, s)| match &s.envoi {
            Envoi::Geste(g) => Some(g.editions.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

fn tableau(s: &Store, id: &str) -> bool {
    s.project.boards.iter().any(|b| b.id == id)
}

/// Le canevas de départ, une membrane « m » posée par Alice, livrée à Bob.
fn avec_une_membrane() -> (Salle, Store, Store) {
    let (mut salle, mut alice, mut bob) = depart();
    let main = alice.project.boards[0].id.clone();
    alice.add_annotation(&main, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    salle.livrer(&mut bob);
    (salle, alice, bob)
}

/// **Le contenu d'un rideau personnel ne part pas** : la fiche part avec sa membrane, son tableau
/// non ; ce qu'Alice y écrit ne fait aucune lettre ; `Ctrl+Z` le défait chez elle.
#[test]
fn rideau_137_le_contenu_d_un_rideau_personnel_ne_part_pas() {
    let (mut salle, mut alice, mut bob) = avec_une_membrane();
    let avant = salle.lettres.len();
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    salle.poster(&mut alice);
    let parti = editions(&salle, avant);
    assert!(
        parti
            .iter()
            .all(|e| !matches!(e, EditionPartagee::Telle(Edit::Board { .. }))),
        "son tableau ne part pas : {parti:?}"
    );
    assert_eq!(parti.len(), 1, "la fiche, dans sa membrane");
    salle.livrer(&mut bob);
    salle.livrer(&mut alice);
    assert_eq!(bob.rideaux_de("m").len(), 1, "Bob a la fiche");
    assert!(!tableau(&bob, &t), "pas le tableau");
    assert!(tableau(&alice, &t));
    let lettres = salle.lettres.len();
    alice.add_annotation(&t, Annotation::text("secret", 0.0, 0.0, "à moi"));
    salle.poster(&mut alice);
    assert_eq!(
        salle.lettres.len(),
        lettres,
        "écrire dans son rideau ne fait aucune lettre"
    );
    assert!(alice.undo(), "Ctrl+Z défait ce qu'elle y a fait");
    let b = alice.project.boards.iter().find(|b| b.id == t).unwrap();
    assert!(b.annotations.is_empty());
    salle.poster(&mut alice);
    assert_eq!(salle.lettres.len(), lettres, "ni le défaire");
    assert!(alice.redo(), "et le refaire");
    salle.poster(&mut alice);
    assert_eq!(salle.lettres.len(), lettres);
    salle.livrer(&mut alice);
    assert!(tableau(&alice, &t), "la salle ne lui retire rien");
}

/// **Défaire la création d'un rideau** retire sa fiche chez Bob ; le retrait de son tableau, que
/// Bob n'a jamais eu, ne part pas — il se reconnaît à la fiche que la membrane portait.
#[test]
fn rideau_137_defaire_un_rideau_ne_dit_pas_son_tableau() {
    let (mut salle, mut alice, mut bob) = avec_une_membrane();
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    let avant = salle.lettres.len();
    assert!(alice.undo());
    salle.poster(&mut alice);
    let parti = editions(&salle, avant);
    assert_eq!(
        parti.len(),
        1,
        "la fiche retirée de sa membrane, rien d'autre : {parti:?}"
    );
    salle.livrer(&mut bob);
    assert!(bob.rideaux_de("m").is_empty());
    assert!(!tableau(&alice, &t));
}

/// **La base d'un canevas qu'on partage** n'a ni le tableau d'un rideau personnel, ni ceux qu'on
/// ouvre depuis lui ; l'onglet regardé, s'il en était un, devient le premier qui part.
#[test]
fn rideau_137_la_base_garde_ses_rideaux_ici() {
    let mut p = Project::new("seul");
    let main = p.boards[0].id.clone();
    p.boards[0]
        .annotations
        .push(Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let mut alice = Store::new("x");
    alice.load_project(p);
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    alice.project.boards.push(Board::new("dedans", "Dedans"));
    let porte = CanvasFolder::new("porte", "Dedans", "dedans");
    (alice
        .project
        .boards
        .iter_mut()
        .find(|b| b.id == t)
        .unwrap()
        .folders)
        .push(porte);
    alice.project.active_board_id.clone_from(&t);
    assert!(alice.partager_ce_canevas("a7"));
    let base = alice
        .prendre_les_sortants()
        .into_iter()
        .find_map(|s| match s.envoi {
            Envoi::Base(p) => Some(p),
            _ => None,
        });
    let base = base.expect("la base");
    let ids: Vec<&str> = base.boards.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(ids, [main.as_str()], "ni le rideau, ni ce qu'il ouvre");
    assert_eq!(base.active_board_id, main);
    assert!(
        tableau(&alice, &t) && tableau(&alice, "dedans"),
        "tout reste ici"
    );
}

/// **Rien de ce qui arrive ne touche le tableau d'un de mes rideaux** : une lettre qui le
/// retirerait (l'homonyme d'un autre appareil, une version d'avant qui en garde une copie) le
/// laisse ici.
#[test]
fn rideau_137_ce_qui_arrive_ne_touche_pas_un_tableau_d_ici() {
    let (mut salle, mut alice, _bob) = avec_une_membrane();
    alice.proprietaire = Some("Alice".into());
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    salle.poster(&mut alice);
    let i = alice.project.boards.iter().position(|b| b.id == t).unwrap();
    let retrait = Edit::Board {
        slot: Slot::removed(i, alice.project.boards[i].clone()),
    };
    let n = salle.lettres.len() as u64 + 1;
    salle.lettres.push((
        n,
        Sortant {
            id: "k3-99".into(),
            main: Main::Humain,
            envoi: Envoi::Geste(GestePartage {
                editions: vec![EditionPartagee::Telle(retrait)],
            }),
        },
    ));
    salle.livrer(&mut alice);
    assert!(tableau(&alice, &t), "son rideau est resté");
}

/// **Un rideau parti avant la règle se rapatrie au retour** (REVENIR) : son tableau prend un nom
/// neuf, que la salle ne connaît pas ; l'ancien est retiré de chez Bob ; rien n'est perdu ici, et
/// ce que Bob avait fait dans sa copie n'entre pas chez Alice.
#[test]
fn rideau_137_un_rideau_parti_se_rapatrie_au_retour() {
    let mut p = Project::new("partagé");
    p.boards[0]
        .annotations
        .push(Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let mut alice = Store::new("x");
    alice.load_project(p);
    alice.proprietaire = Some("Alice".into());
    let t = alice.creer_un_rideau("m", alice_proprietaire(), 1).unwrap();
    alice.add_annotation(&t, Annotation::text("secret", 0.0, 0.0, "à moi"));
    // La salle d'avant la règle : la base portait tout.
    let mut salle = Salle::default();
    let base = Envoi::Base(Box::new(alice.project.clone()));
    let (id, main) = ("a7-1".to_string(), Main::Humain);
    salle.lettres.push((
        1,
        Sortant {
            id,
            main,
            envoi: base,
        },
    ));
    let mut bob = salle.rejoindre("k3", true);
    // Bob sait qui il est (le bureau le pose toujours) : le rideau d'Alice n'est pas à lui.
    bob.proprietaire = Some("Bob".into());
    assert!(tableau(&bob, &t), "la copie partie avant la règle");
    // Une version d'avant la règle, chez Bob, écrit dans sa copie (la nôtre ne l'enverrait pas).
    let de_bob = Edit::Annotation {
        board: t.clone(),
        slot: Slot::inserted(1, Annotation::text("de-bob", 50.0, 50.0, "chez elle")),
    };
    let n = salle.lettres.len() as u64 + 1;
    salle.lettres.push((
        n,
        Sortant {
            id: "k3-1".into(),
            main: Main::Humain,
            envoi: Envoi::Geste(GestePartage {
                editions: vec![EditionPartagee::Telle(de_bob)],
            }),
        },
    ));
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
    let retenu = Some((1, crate::store::journal::par_propriete::Lecture::ParChamp));
    let revenu = alice
        .revenir_dans_la_salle(garde, retenu, "a7", true)
        .unwrap();
    assert_eq!(revenu.rapatries, 1);
    let neuf = alice.rideaux_de("m")[0].board_id.clone().unwrap();
    assert_ne!(neuf, t, "un nom neuf");
    assert!(!tableau(&alice, &t));
    let b = alice.project.boards.iter().find(|b| b.id == neuf).unwrap();
    let ids: Vec<&str> = b.annotations.iter().map(Annotation::id).collect();
    assert_eq!(ids, ["secret"], "tout est là, rien de Bob");
    let avant = salle.lettres.len();
    salle.poster(&mut alice);
    let parti = editions(&salle, avant);
    let tableaux_partis = |inseres: bool| {
        (parti.iter())
            .filter_map(|e| match e {
                EditionPartagee::Telle(Edit::Board { slot }) => {
                    let b = if inseres { &slot.after } else { &slot.before };
                    (slot.after.is_some() == inseres).then(|| b.as_ref().unwrap().id.clone())
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        tableaux_partis(false),
        [t.as_str()],
        "l'ancien est retiré de la salle"
    );
    assert!(tableaux_partis(true).is_empty(), "le neuf ne part pas");
    salle.livrer(&mut bob);
    assert!(
        !tableau(&bob, &t) && !tableau(&bob, &neuf),
        "Bob n'a plus rien"
    );
    assert!(alice.undo(), "Ctrl+Z le défait ici");
    let avant = salle.lettres.len();
    salle.poster(&mut alice);
    assert!(
        tableaux_partis_depuis(&salle, avant).is_empty(),
        "sans rien renvoyer"
    );
}

/// Les tableaux posés par les lettres de la salle depuis la `depuis`-ième.
fn tableaux_partis_depuis(salle: &Salle, depuis: usize) -> Vec<String> {
    (editions(salle, depuis).into_iter())
        .filter_map(|e| match e {
            EditionPartagee::Telle(Edit::Board { slot }) => slot.after.map(|b| b.id),
            _ => None,
        })
        .collect()
}
