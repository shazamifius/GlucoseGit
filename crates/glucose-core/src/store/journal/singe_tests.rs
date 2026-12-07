//! Les épreuves du singe : ce qu'un geste pose, ce que le journal dit de ses piles, et l'abandon
//! d'une transaction ouverte.

use super::*;
use crate::types::{Board, BoardImage, Project};

fn image(id: &str) -> BoardImage {
    BoardImage::new(id, 0.0, 0.0, 10.0, 10.0)
}

fn pose(board: &str, id: &str) -> Edit {
    Edit::Image {
        board: board.to_string(),
        slot: Slot::inserted(0, image(id)),
    }
}

#[test]
fn test_un_geste_dit_les_images_qu_il_pose_et_ou() {
    let mut tx = Transaction::default();
    tx.push(pose("main", "i1"));
    // Une image retirée n'est pas posée : son « après » est vide.
    tx.push(Edit::Image {
        board: "main".into(),
        slot: Slot::removed(0, image("partie")),
    });
    // Un tableau rétabli pose ses images, chacune avec son tableau.
    let mut b2 = Board::new("b2", "deux");
    b2.images = vec![image("x"), image("y")];
    tx.push(Edit::Board {
        slot: Slot::inserted(1, b2.clone()),
    });
    // Un tableau retiré n'en pose aucune.
    tx.push(Edit::Board {
        slot: Slot::removed(2, b2),
    });
    let ou: Vec<(&str, &str)> = tx
        .images_posees_et_ou()
        .into_iter()
        .map(|(b, i)| (b, i.id.as_str()))
        .collect();
    assert_eq!(ou, [("main", "i1"), ("b2", "x"), ("b2", "y")]);
    let ids: Vec<&str> = tx.images_posees().iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, ["i1", "x", "y"]);
    assert!(Transaction::default().images_posees().is_empty());
}

#[test]
fn test_les_piles_du_journal_se_disent() {
    let mut p = Project::new("p");
    let mut j = Journal::new(50);
    assert!(!j.can_undo() && !j.can_redo());
    assert_eq!((j.depth(), j.redo_depth()), (0, 0));
    for id in ["a", "b", "c"] {
        let e = pose("main", id);
        assert!(e.apply(&mut p));
        j.record(e);
    }
    assert!(j.can_undo() && !j.can_redo());
    assert_eq!((j.depth(), j.redo_depth()), (3, 0));
    assert!(j.undo(&mut p));
    assert!(j.undo(&mut p));
    assert!(j.can_undo() && j.can_redo());
    assert_eq!((j.depth(), j.redo_depth()), (1, 2));
    assert!(j.undo(&mut p));
    assert!(!j.can_undo());
    assert_eq!((j.depth(), j.redo_depth()), (0, 3));
}

#[test]
fn test_abandonner_un_geste_ouvert_le_defait_et_garde_l_histoire() {
    let mut p = Project::new("p");
    let mut j = Journal::new(50);
    assert!(!j.cancel(&mut p), "hors transaction");
    let avant = pose("main", "garde");
    assert!(avant.apply(&mut p));
    j.record(avant);
    // Un geste ouvert vide : rien à défaire, l'histoire reste.
    j.begin();
    assert!(j.cancel(&mut p));
    assert!(j.can_undo());
    // Un geste ouvert qui a écrit : l'abandon le défait, et l'histoire reste.
    j.begin();
    let e = pose("main", "perdu");
    assert!(e.apply(&mut p));
    j.record(e);
    assert!(j.cancel(&mut p));
    let ids =
        |p: &Project| -> Vec<String> { p.boards[0].images.iter().map(|i| i.id.clone()).collect() };
    assert_eq!(ids(&p), ["garde"]);
    assert!(j.can_undo(), "ce qui précédait reste défaisable");
    assert_eq!(j.depth(), 1);
    // Un abandon qui ne peut pas se défaire (le projet a changé sous lui) vide l'histoire.
    j.begin();
    j.record(pose("main", "fantome"));
    assert!(j.cancel(&mut p));
    assert!(!j.can_undo(), "l'histoire n'est plus sûre : elle est vidée");
}

#[test]
fn test_un_preset_s_applique_au_projet_et_se_retire_de_meme() {
    use crate::types::Preset;
    let mut p = Project::new("p");
    let n = p.presets.len();
    let preset = Preset {
        id: "sing".into(),
        name: "singe".into(),
        description: String::new(),
        slots: Vec::new(),
        is_builtin: false,
        created_at: 0,
    };
    let pose = Edit::Preset {
        slot: Slot::inserted(n, preset.clone()),
    };
    assert!(pose.apply(&mut p));
    assert_eq!(p.presets.len(), n + 1);
    assert_eq!(p.presets[n], preset);
    let retire = Edit::Preset {
        slot: Slot::removed(n, preset),
    };
    assert!(retire.apply(&mut p));
    assert_eq!(p.presets.len(), n);
    assert!(!retire.apply(&mut p), "il n'y est plus");
}
