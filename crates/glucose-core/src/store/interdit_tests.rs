//! **Ce qu'un autre appareil n'a pas le droit de faire au rideau d'Alice**, refus par refus, et la seule chose qu'un second appareil
//! d'elle peut.

use super::super::journal::partage::Deplacement;
use super::super::journal::{Main, Slot};
use super::*;
use crate::curtain_model::{create_curtain, CurtainOwner};
use crate::salle::lettre::{Corps, Lettre};
use crate::types::{Board, CurtainVisibility, Project};

const RIDEAU: &str = "rideau-a7-3~appareila7-a7-4";
const DEDANS: &str = "rideau-a7-3~appareila7-a7-4/a7-5";
const D_ALICE: DeQui = ("appareila7", Some("Alice"));
const D_ALICE_AILLEURS: DeQui = ("mobile0000", Some("Alice"));
const DE_BOB: DeQui = ("appareilk3", Some("Bob"));

fn mot() -> Annotation {
    Annotation::text("t", 0.0, 0.0, "t")
}

/// La membrane « m » ; `rideau` : elle porte la fiche de celui d'Alice, retouchée.
fn membrane(rideau: Option<&dyn Fn(&mut MembraneCurtain)>) -> Annotation {
    let mut m = Annotation::membrane("m", 0.0, 0.0, 400.0, 300.0);
    if let (Annotation::Membrane { curtains, .. }, Some(retouche)) = (&mut m, rideau) {
        let elle = CurtainOwner {
            id: "Alice".into(),
            name: "Alice".into(),
            color: "#ff0000".into(),
        };
        let mut c = create_curtain(format!("curtain-{RIDEAU}"), elle, 0);
        c.board_id = Some(RIDEAU.into());
        c.visibility = CurtainVisibility::Shared;
        retouche(&mut c);
        curtains.push(c);
    }
    m
}

fn avec() -> Annotation {
    membrane(Some(&|_| {}))
}

fn note(slot: Slot<Annotation>) -> Edit {
    Edit::Annotation {
        board: "main".into(),
        slot,
    }
}

fn tableau(slot: Slot<Board>) -> Edit {
    Edit::Board { slot }
}

fn dossier(ouvre: &str) -> CanvasFolder {
    CanvasFolder::new("d", "Dossier", ouvre)
}

fn geste(edits: Vec<Edit>) -> GestePartage {
    GestePartage {
        editions: edits.into_iter().map(EditionPartagee::Telle).collect(),
    }
}

/// Ce que dit la règle, et ce qu'en fait la lecture : la lettre écartée est vide, l'autre intacte.
fn refuse(edits: Vec<Edit>, de_qui: DeQui) -> bool {
    let g = geste(edits);
    let touche = interdit(g.touches(), de_qui, &|_| false).map(str::to_string);
    let lue = ecarter(g.clone(), de_qui);
    match &touche {
        Some(r) => assert_eq!((r.as_str(), lue), (RIDEAU, GestePartage::default())),
        // Chez elle aussi, un rideau ouvert ne contient que des nœuds.
        None if mal_range(g.touches()).is_some() => assert_eq!(lue, GestePartage::default()),
        None => assert_eq!(lue, g),
    }
    touche.is_some()
}

/// Chaque façon d'y toucher, et son nom.
fn atteintes() -> Vec<(&'static str, Edit)> {
    let ecrit = |board: &str| Edit::Annotation {
        board: board.into(),
        slot: Slot::inserted(0, mot()),
    };
    let ouvre = |d| Edit::Folder {
        board: "main".into(),
        slot: Slot::inserted(0, d),
    };
    let mut porte = Board::new("board-1", "x");
    porte.annotations.push(avec());
    let mut mene = Board::new("board-1", "x");
    mene.folders.push(dossier(DEDANS));
    let ferme = membrane(Some(&|c| c.visibility = CurtainVisibility::Private));
    let renomme = membrane(Some(&|c| c.owner_name = "Bob".into()));
    vec![
        ("y écrire", ecrit(RIDEAU)),
        ("écrire dans son dossier", ecrit(DEDANS)),
        (
            "poser son tableau",
            tableau(Slot::inserted(1, Board::new(RIDEAU, "x"))),
        ),
        (
            "poser un tableau dedans",
            tableau(Slot::inserted(1, Board::new(DEDANS, "x"))),
        ),
        ("poser sa fiche", note(Slot::inserted(0, avec()))),
        (
            "la remettre",
            note(Slot::changed(0, membrane(None), avec())),
        ),
        ("la fermer", note(Slot::changed(0, avec(), ferme))),
        ("changer son nom", note(Slot::changed(0, avec(), renomme))),
        ("l'ouvrir par un dossier", ouvre(dossier(RIDEAU))),
        ("ouvrir ce qu'il contient", ouvre(dossier(DEDANS))),
        (
            "un tableau qui porte sa fiche",
            tableau(Slot::inserted(1, porte)),
        ),
        ("un tableau qui le montre", tableau(Slot::inserted(1, mene))),
    ]
}

/// Le retrait de la membrane, et de ce que son rideau contient.
fn retrait() -> Vec<Edit> {
    vec![
        note(Slot::removed(0, avec())),
        tableau(Slot::removed(1, Board::new(RIDEAU, "x"))),
        tableau(Slot::removed(1, Board::new(DEDANS, "x"))),
    ]
}

/// **Chaque atteinte se refuse à tout autre appareil**, le sien compris ; à celui qui l'a ouvert, aucune.
#[test]
fn interdit_536_chaque_atteinte_se_refuse() {
    for (quoi, edit) in atteintes() {
        for autre in [DE_BOB, D_ALICE_AILLEURS, ("", Some("Alice")), ("", None)] {
            assert!(refuse(vec![edit.clone()], autre), "{quoi} : {autre:?}");
        }
        assert!(!refuse(vec![edit], D_ALICE), "{quoi} : chez elle");
    }
}

/// **Un glisser aussi**, dans le rideau comme dans ce qu'il ouvre.
#[test]
fn interdit_536_un_glisser_se_refuse() {
    for (ou, touche) in [(RIDEAU, true), (DEDANS, true), ("main", false)] {
        let g = GestePartage {
            editions: vec![EditionPartagee::Deplacement(Deplacement {
                board: ou.into(),
                delta: (1.0, 0.0),
                images: Vec::new(),
                annotations: vec!["t".into()],
                bouts: Vec::new(),
                folders: Vec::new(),
            })],
        };
        assert_eq!(
            interdit(g.touches(), DE_BOB, &|_| false).is_some(),
            touche,
            "{ou}"
        );
        assert_eq!(interdit(g.touches(), D_ALICE, &|_| false), None, "{ou}");
    }
}

/// **La lettre entière tombe** : ce qu'elle fait ailleurs aussi, d'où que vienne l'atteinte.
#[test]
fn interdit_536_la_lettre_tombe_entiere() {
    let ailleurs = note(Slot::inserted(0, mot()));
    assert!(!refuse(vec![ailleurs.clone()], DE_BOB));
    for (quoi, edit) in atteintes() {
        assert!(refuse(vec![ailleurs.clone(), edit], DE_BOB), "{quoi}");
    }
}

/// **Un appareil du même propriétaire retire la membrane avec le rideau** ; un autre, non. Mais ni l'un sans l'autre, ni en y
/// écrivant au passage.
#[test]
fn interdit_536_le_meme_proprietaire_peut_le_retirer() {
    assert!(!refuse(retrait(), D_ALICE_AILLEURS));
    let mut a_rebours = retrait();
    a_rebours.reverse();
    assert!(!refuse(a_rebours, D_ALICE_AILLEURS), "dans tout ordre");
    let mut porte = Board::new("board-1", "x");
    porte.annotations.push(avec());
    let mut avec_son_tableau = retrait();
    avec_son_tableau[0] = tableau(Slot::removed(2, porte));
    assert!(
        !refuse(avec_son_tableau, D_ALICE_AILLEURS),
        "avec le tableau de sa membrane"
    );
    for autre in [DE_BOB, ("mobile0000", None)] {
        assert!(refuse(retrait(), autre), "{autre:?}");
        assert!(refuse(vec![retrait().remove(0)], autre), "{autre:?}");
    }
    assert!(
        refuse(retrait().split_off(1), D_ALICE_AILLEURS),
        "le tableau seul"
    );
    for (quoi, edit) in atteintes() {
        // Reposer sa fiche ailleurs n'est plus la retirer ; le reste y écrit.
        let mut et = retrait();
        et.push(edit);
        assert!(refuse(et, D_ALICE_AILLEURS), "{quoi}, au passage");
    }
}

/// **Ce qui ne lui fait rien se peut** : déplacer ou agrandir sa membrane, régler la part de l'écran, écrire à côté.
#[test]
fn interdit_536_le_reste_se_peut() {
    let mut bouge = avec();
    bouge.translate(5.0, 5.0);
    let reglee = membrane(Some(&|c| c.collapsed_ratio = Some(0.4)));
    for apres in [bouge, reglee] {
        assert!(!refuse(vec![note(Slot::changed(0, avec(), apres))], DE_BOB));
    }
    let mut porte = Board::new("board-1", "x");
    porte.annotations.push(avec());
    porte.folders.push(dossier(DEDANS));
    let mut nomme = porte.clone();
    nomme.name = "y".into();
    assert!(!refuse(
        vec![tableau(Slot::changed(1, porte, nomme))],
        DE_BOB
    ));
    let ouvre = Edit::Folder {
        board: "main".into(),
        slot: Slot::removed(0, dossier(RIDEAU)),
    };
    assert!(!refuse(vec![ouvre], DE_BOB), "ôter un dossier qui y menait");
}

/// **Un appareil se reconnaît à sa marque entière** : ni un début, ni une suite, ni la racine ne suffit.
#[test]
fn interdit_536_la_marque_se_compare_entiere() {
    let y_ecrit = || atteintes().remove(0).1;
    for presque in ["appareila", "appareila77", "a7", "appareila7-a7"] {
        assert!(
            refuse(vec![y_ecrit()], (presque, Some("Alice"))),
            "{presque}"
        );
    }
}

/// **Lue, la lettre dit déjà ce qu'elle vaut** : la marque scellée et le nom qu'elle porte décident ; une version qui ne dit pas
/// son appareil n'y touche pas.
#[test]
fn interdit_536_la_lecture_d_une_lettre_ecarte() {
    let lue = |(appareil, nom): DeQui, edits: Vec<Edit>| {
        let lettre = Lettre {
            marque: "k3".into(),
            appareil: appareil.into(),
            nom: nom.unwrap_or_default().into(),
            couleur: 1,
            main: Main::Humain,
            corps: Corps::Geste(geste(edits)),
        };
        let lue = Lettre::lire(&lettre.ecrire()).unwrap();
        assert_eq!((&*lue.marque, &*lue.appareil), ("k3", appareil));
        match lue.corps {
            Corps::Geste(g) => g.editions.len(),
            autre => panic!("{autre:?}"),
        }
    };
    let y_ecrit = || vec![atteintes().remove(0).1];
    assert_eq!(lue(D_ALICE, y_ecrit()), 1);
    for autre in [DE_BOB, D_ALICE_AILLEURS, ("", Some("Alice"))] {
        assert_eq!(lue(autre, y_ecrit()), 0, "{autre:?}");
    }
    assert_eq!(lue(D_ALICE_AILLEURS, retrait()), 3);
    assert_eq!(lue(DE_BOB, retrait()), 0);
}

/// **À la main qui fait, le même refus** : rien ne bouge, et l'on sait de qui il est.
#[test]
fn interdit_536_le_geste_d_ici_se_defait() {
    let mut p = Project::new("p");
    p.boards[0].annotations.push(avec());
    p.boards.push(Board::new(RIDEAU, "x"));
    for (de_qui, permis) in [(D_ALICE, true), (DE_BOB, false)] {
        let mut s = crate::store::Store::new("x");
        s.load_project(p.clone());
        s.appareil = de_qui.0.into();
        s.proprietaire = de_qui.1.map(str::to_string);
        s.add_annotation(RIDEAU, mot());
        assert_eq!(s.project == p, !permis, "{de_qui:?}");
        assert_eq!(
            s.rideau_refuse.take(),
            (!permis).then(|| "Alice".to_string())
        );
    }
}
