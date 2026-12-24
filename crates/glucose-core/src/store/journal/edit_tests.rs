//! Le poids d'une entrée (JRN-1) et le déplacement hors bornes (JRN-2, JRN-4) : gardes du singe.

use super::*;
use crate::types::{Annotation, BoardImage, BoardZone, CanvasFolder, Project};
use std::mem::size_of;

fn nom(avant: &str, apres: &str) -> Whole<String> {
    Whole::new(avant.into(), apres.into())
}

#[test]
fn test_the_weight_of_a_slot_counts_each_side_once() {
    let img = BoardImage::new("i", 0.0, 0.0, 1.0, 1.0);
    let un = size_of::<BoardImage>();
    let pose = Edit::Image {
        board: "b".into(),
        slot: Slot::inserted(0, img.clone()),
    };
    let change = Edit::Image {
        board: "b".into(),
        slot: Slot::changed(0, img.clone(), img),
    };
    assert_eq!(pose.weight(), un);
    assert_eq!(change.weight(), 2 * un);
    let note = Edit::Annotation {
        board: "b".into(),
        slot: Slot::removed(0, Annotation::text("a", 0.0, 0.0, "t")),
    };
    assert_eq!(note.weight(), size_of::<Annotation>());
    let dossier = Edit::Folder {
        board: "b".into(),
        slot: Slot::inserted(0, CanvasFolder::new("f", "F", "c")),
    };
    assert_eq!(dossier.weight(), size_of::<CanvasFolder>());
}

#[test]
fn test_the_weight_of_a_name_is_its_two_lengths() {
    assert_eq!(
        Edit::BoardName {
            board: "b".into(),
            whole: nom("ab", "cde")
        }
        .weight(),
        5
    );
    assert_eq!(
        Edit::ProjectName {
            whole: nom("a", "bcd")
        }
        .weight(),
        4
    );
    assert_eq!(
        Edit::ActiveBoard {
            whole: nom("abc", "de")
        }
        .weight(),
        5
    );
}

#[test]
fn test_the_weight_of_an_order_is_the_sum_of_its_identifiers() {
    let whole = Whole::new(vec!["ab".to_string(), "c".into()], vec!["defg".to_string()]);
    assert_eq!(Edit::BoardOrder { whole }.weight(), 7);
}

#[test]
fn test_the_weight_of_a_translation_is_one_rank_per_element() {
    let e = Edit::Translation {
        board: "b".into(),
        delta: (1.0, 1.0),
        images: vec![0, 1],
        annotations: vec![0, 1, 2],
        folders: vec![0],
        bouts: vec![
            (
                0,
                Bouts {
                    origine: true,
                    cible: false
                }
            );
            2
        ],
    };
    assert_eq!(
        e.weight(),
        6 * size_of::<u32>() + 2 * size_of::<(u32, Bouts)>()
    );
}

#[test]
fn test_a_bout_alone_follows_only_if_one_end_does() {
    assert!(Bouts {
        origine: true,
        cible: false
    }
    .suit());
    assert!(Bouts {
        origine: false,
        cible: true
    }
    .suit());
    assert!(!Bouts {
        origine: false,
        cible: false
    }
    .suit());
}

fn projet() -> Project {
    let mut p = Project::new("t");
    let b = &mut p.boards[0];
    b.images.push(BoardImage::new("i", 0.0, 0.0, 1.0, 1.0));
    b.annotations
        .push(Annotation::arrow("a", 0.0, 0.0, 1.0, 1.0));
    b.folders.push(CanvasFolder::new("f", "F", "c"));
    p
}

fn translation(images: u32, annotations: u32, folders: u32, bout: u32) -> Edit {
    Edit::Translation {
        board: projet().boards[0].id.clone(),
        delta: (5.0, 5.0),
        images: vec![images],
        annotations: vec![annotations],
        folders: vec![folders],
        bouts: vec![(
            bout,
            Bouts {
                origine: true,
                cible: true,
            },
        )],
    }
}

#[test]
fn test_a_translation_within_bounds_is_applied() {
    let mut p = projet();
    assert!(translation(0, 0, 0, 0).apply(&mut p));
    assert_eq!(p.boards[0].images[0].x, 5.0);
}

#[test]
fn test_a_translation_one_rank_past_any_list_is_refused_and_writes_nothing() {
    for e in [
        translation(1, 0, 0, 0),
        translation(0, 1, 0, 0),
        translation(0, 0, 1, 0),
        translation(0, 0, 0, 1),
    ] {
        let mut p = projet();
        assert!(!e.apply(&mut p));
        assert_eq!(p, projet(), "rien ne doit avoir bougé");
    }
}

#[test]
fn test_the_weight_of_zones_counts_both_lists() {
    use crate::types::BoardZone;
    let z = |n: &str| BoardZone::new(n, 0.0, 0.0, 1.0, 1.0);
    let whole = Whole::new(vec![z("a"), z("b")], vec![z("c"), z("d"), z("e")]);
    assert_eq!(
        Edit::Zones {
            board: "b".into(),
            whole
        }
        .weight(),
        5 * size_of::<BoardZone>()
    );
}

#[test]
fn test_the_weight_of_a_storyboard_is_its_size_plus_its_field_names() {
    use crate::types::{Grille, Storyboard};
    let s = Storyboard::neuf("s", Grille::default());
    let noms: usize = s.champs.iter().map(|c| c.nom.len()).sum();
    assert!(noms > 1, "le test veut des noms de champs");
    let un = size_of::<Storyboard>() + noms;
    let pose = Edit::Storyboard {
        board: "b".into(),
        slot: Slot::inserted(0, s.clone()),
    };
    assert_eq!(pose.weight(), un);
    let change = Edit::Storyboard {
        board: "b".into(),
        slot: Slot::changed(0, s.clone(), s),
    };
    assert_eq!(change.weight(), 2 * un);
}

/// **Les zones se posent en bloc : l'avant se ramène comme l'après** (fiche 436). Une lettre d'une autre version les porte bruts
/// tous les deux, et l'avant dit si quelqu'un d'autre y a touché.
#[test]
fn nombre_436_les_zones_ramenent_leurs_deux_etats() {
    let zones = |x: f64| vec![BoardZone::new("z", x, 0.0, 10.0, 10.0)];
    let mut e = Edit::Zones {
        board: "b".into(),
        whole: Whole::new(zones(1e300), zones(-1e300)),
    };
    e.ramener(&mut Default::default());
    let Edit::Zones { whole, .. } = e else {
        unreachable!()
    };
    let bord = crate::monde::MONDE;
    assert_eq!((whole.before[0].x, whole.after[0].x), (bord - 10.0, -bord));
}
