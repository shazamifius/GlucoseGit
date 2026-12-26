//! **Ce qu'une lettre a le droit de nommer** (PARTAGE-3) : la fiche personnelle d'un autre ne nomme que son tableau à lui, un
//! tableau d'ici garde son nom, et un nœud posé à la place d'un autre reste un nœud neuf.

use super::tests::{depart, Salle};
use super::*;
use crate::curtain_model::{create_curtain, CurtainOwner};
use crate::salle::lettre::{Corps, Lettre};
use crate::store::journal::partage::EditionPartagee;
use crate::store::journal::reste_ici::tableaux_d_ici;
use crate::store::journal::{Edit, Slot};
use crate::types::{Annotation, Board, CanvasFolder};

const T: &str = "main";

fn qui(nom: &str) -> CurtainOwner {
    CurtainOwner {
        id: nom.into(),
        name: nom.into(),
        color: "#0000ff".into(),
    }
}

/// Une lettre de Bob, telle quelle.
fn dire(salle: &mut Salle, id: &str, editions: Vec<Edit>) {
    let editions = editions.into_iter().map(EditionPartagee::Telle).collect();
    let n = salle.lettres.len() as u64 + 1;
    let envoi = Envoi::Geste(GestePartage { editions });
    let (id, main) = (id.into(), Main::Humain);
    salle.lettres.push((n, Sortant { id, main, envoi }));
}

/// La membrane « m2 », avec la fiche personnelle « c » de `a_qui`, qui nomme `tableau`.
fn porte(a_qui: &str, tableau: &str, couleur: &str) -> Annotation {
    let mut fiche = create_curtain("c", qui(a_qui), 0);
    fiche.board_id = Some(tableau.into());
    fiche.owner_color = couleur.into();
    let mut m = Annotation::membrane("m2", 0.0, 400.0, 400.0, 300.0);
    if let Annotation::Membrane { curtains, .. } = &mut m {
        curtains.push(fiche);
    }
    m
}

fn poser(note: Annotation) -> Edit {
    let slot = Slot::inserted(0, note);
    Edit::Annotation {
        board: T.into(),
        slot,
    }
}

fn a_deux() -> (Salle, Store, Store) {
    let (salle, mut alice, mut bob) = depart();
    alice.proprietaire = Some("Alice".into());
    bob.proprietaire = Some("Bob".into());
    (salle, alice, bob)
}

fn livrer(salle: &Salle, tous: [&mut Store; 2]) {
    for s in tous {
        salle.livrer(s);
    }
}

fn a(s: &Store, tableau: &str) -> bool {
    s.project.boards.iter().any(|b| b.id == tableau)
}

/// **Un tableau à tous le reste, quoi qu'une fiche en dise** : seule, posée avec un tableau, ou à côté d'un tableau du même nom.
/// Ce qu'Alice y fait part toujours, et le rideau qu'elle crée ensuite ne le retire à personne.
#[test]
fn partage_3_une_fiche_recue_ne_ferme_pas_un_tableau_a_tous() {
    let mut avec_la_porte = Board::new("board-8", "");
    avec_la_porte.annotations.push(porte("Alice", T, "#1"));
    let en_double = Edit::Board {
        slot: Slot::inserted(1, Board::new(T, "")),
    };
    let lettres = [
        vec![poser(porte("Bob", T, "#1"))],
        vec![poser(porte("Alice", T, "#1"))],
        vec![Edit::Board {
            slot: Slot::inserted(1, avec_la_porte),
        }],
        vec![en_double, poser(porte("Alice", T, "#1"))],
    ];
    for (i, lettre) in lettres.into_iter().enumerate() {
        let (mut salle, mut alice, mut bob) = a_deux();
        dire(&mut salle, "k3-50", lettre);
        livrer(&salle, [&mut alice, &mut bob]);
        assert!(
            tableaux_d_ici(&alice.project, None).is_empty(),
            "lettre {i}"
        );
        alice.update_image(T, "a", |x| x.x = 42.0);
        alice.add_annotation(T, Annotation::membrane("m3", 0.0, 900.0, 400.0, 300.0));
        alice.creer_un_rideau("m3", qui("Alice"), 1).unwrap();
        salle.poster(&mut alice);
        livrer(&salle, [&mut alice, &mut bob]);
        // Le quatrième pose un tableau du même nom, qui remplace le premier chez les deux.
        let photo = (i < 3).then_some(42.0);
        for s in [&alice, &bob] {
            assert!(a(s, T), "lettre {i}");
            assert_eq!(super::tests::x_de(s, "a"), photo, "lettre {i}");
        }
    }
}

/// **Le rideau personnel d'une version d'avant arrive avec son tableau** : il reste derrière son rideau, et y reste quand une
/// lettre de plus change sa couleur.
#[test]
fn partage_3_la_fiche_d_un_autre_garde_son_tableau() {
    let (mut salle, mut alice, mut bob) = a_deux();
    let tableau = Edit::Board {
        slot: Slot::inserted(1, Board::new("board-7", "Rideau")),
    };
    let editions = vec![tableau, poser(porte("Bob", "board-7", "#1"))];
    dire(&mut salle, "k3-50", editions);
    livrer(&salle, [&mut alice, &mut bob]);
    let slot = Slot::changed(
        0,
        porte("Bob", "board-7", "#1"),
        porte("Bob", "board-7", "#2"),
    );
    let board = T.into();
    dire(&mut salle, "k3-51", vec![Edit::Annotation { board, slot }]);
    livrer(&salle, [&mut alice, &mut bob]);
    let ici = tableaux_d_ici(&alice.project, None);
    assert!(ici.contains("board-7"), "{ici:?}");
    let couleurs =
        (alice.project.boards.iter().flat_map(|b| &b.annotations)).filter_map(|n| match n {
            Annotation::Membrane { curtains, .. } => {
                curtains.first().map(|c| c.owner_color.clone())
            }
            _ => None,
        });
    assert_eq!(couleurs.collect::<Vec<_>>(), ["#2"]);
}

/// **Un tableau d'ici ne change pas de nom de la main d'un autre.**
#[test]
fn partage_3_un_tableau_d_ici_garde_son_nom() {
    let (mut salle, mut alice, _) = a_deux();
    alice.add_annotation(T, Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0));
    let t = alice.creer_un_rideau("m", qui("Alice"), 1).unwrap();
    alice.add_annotation(&t, Annotation::text("note", 0.0, 0.0, "à moi"));
    salle.poster(&mut alice);
    salle.livrer(&mut alice);
    let slot = Slot::changed(1, Board::new(t.clone(), ""), Board::new("autre", ""));
    dire(&mut salle, "k3-50", vec![Edit::Board { slot }]);
    salle.livrer(&mut alice);
    let ici = alice.project.boards.iter().find(|b| b.id == t);
    assert!(ici.is_some_and(|b| b.annotation("note").is_some()));
    assert!(!a(&alice, "autre"));
}

/// **Une note posée à la place d'une autre, dans le même geste, est une note neuve** : elle arrive chez Bob telle quelle, qu'il
/// ait retiré ou colorié l'ancienne au même instant.
#[test]
fn partage_3_une_note_posee_a_la_place_d_une_autre_reste() {
    for retire in [true, false] {
        let (mut salle, mut alice, mut bob) = depart();
        alice.add_annotation(T, Annotation::text("vieille", 0.0, 0.0, "vieille"));
        salle.poster(&mut alice);
        livrer(&salle, [&mut alice, &mut bob]);
        if retire {
            bob.remove_annotations(T, &["vieille"]);
        } else {
            bob.update_annotation(T, "vieille", |a| {
                if let Annotation::Text { color, .. } = a {
                    *color = Some("#ff0000".into());
                }
            });
        }
        salle.poster(&mut bob);
        let neuve = Annotation::text("neuve", 0.0, 0.0, "neuve");
        alice.begin_live_edit();
        alice.remove_annotations(T, &["vieille"]);
        alice.add_annotation(T, neuve.clone());
        alice.end_live_edit();
        salle.poster(&mut alice);
        livrer(&salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            assert_eq!(
                s.project.boards[0].annotations,
                std::slice::from_ref(&neuve),
                "retirée : {retire}"
            );
        }
    }
}

fn dossier_vers(tableau: &str) -> CanvasFolder {
    CanvasFolder {
        id: "d".into(),
        name: String::new(),
        color: String::new(),
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 100.0,
        child_board_id: tableau.into(),
        mirror_of: None,
        mirror_source: None,
    }
}

/// La base voyage : elle s'écrit, puis se lit chez Bob.
fn voyager(base: &mut Box<Project>) {
    let lettre = Lettre {
        marque: "a7".into(),
        appareil: "x".into(),
        nom: "Alice".into(),
        couleur: 0,
        main: Main::Humain,
        corps: Corps::Base(base.clone()),
    };
    let Corps::Base(lue) = Lettre::lire(&lettre.ecrire()).unwrap().corps else {
        panic!("une base")
    };
    *base = lue;
}

/// **Un vrai rideau reste un rideau** : une version d'avant laissait partir le tableau du sien avec sa fiche. Il ne devient pas
/// un onglet chez qui rejoint.
#[test]
fn base_357_le_rideau_d_une_version_d_avant_reste_ferme() {
    let mut base = Box::new(Project::new("partagé"));
    base.boards.push(Board::new("board-7", "Rideau"));
    base.boards[0]
        .annotations
        .push(porte("Alice", "board-7", "#1"));
    voyager(&mut base);
    assert!(tableaux_d_ici(&base, None).contains("board-7"));
}

/// **🐞 357 — la base d'un canevas qu'on rejoint n'est pas crue non plus** : son auteur y a glissé une fiche personnelle, au nom
/// de Bob ou d'un autre, qui ferme le tableau commun où elle est posée — tout droit, ou par un dossier qui y ramène. Ce que Bob
/// écrit part quand même, et son rideau ne retire le tableau à personne.
#[test]
fn base_357_une_porte_ne_ferme_pas_la_piece_ou_elle_est() {
    for (nom, par_un_dossier) in [("Bob", false), ("Eve", false), ("Bob", true)] {
        let (mut salle, mut alice, _) = a_deux();
        let Envoi::Base(base) = &mut salle.lettres[0].1.envoi else {
            panic!("la base d'abord")
        };
        let vise = if par_un_dossier { "board-8" } else { T };
        base.boards[0].annotations.push(porte(nom, vise, "#1"));
        let mut detour = Board::new("board-8", "");
        detour.folders.push(dossier_vers(T));
        base.boards.push(detour);
        voyager(base);
        let mut bob = salle.rejoindre("k9", true);
        bob.proprietaire = Some("Bob".into());
        assert!(
            tableaux_d_ici(&bob.project, None).is_empty(),
            "{nom}, {par_un_dossier}"
        );
        bob.update_image(T, "a", |x| x.x = 42.0);
        bob.add_annotation(T, Annotation::membrane("m3", 0.0, 900.0, 400.0, 300.0));
        bob.creer_un_rideau("m3", qui("Bob"), 1).unwrap();
        salle.poster(&mut bob);
        livrer(&salle, [&mut alice, &mut bob]);
        for s in [&alice, &bob] {
            assert_eq!(super::tests::x_de(s, "a"), Some(42.0), "{nom}");
        }
    }
}
