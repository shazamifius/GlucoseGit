//! Un nœud suivi en remontant, contre le même document rejoué en avant.

use super::*;
use crate::hasard::Hasard;
use crate::store::Store;
use crate::types::{Annotation, BoardImage, CanvasFolder};
use std::collections::BTreeSet;

/// Tous les nœuds d'un tableau, et où ils sont.
fn tous(projet: &Project) -> Vec<(String, Place)> {
    let mut v = Vec::new();
    for b in &projet.boards {
        let place = |l, k| (b.id.clone(), l, k);
        for (k, a) in b.annotations.iter().enumerate() {
            v.push((a.id().to_string(), place(Liste::Annotations, k)));
        }
        for (k, i) in b.images.iter().enumerate() {
            v.push((i.id.clone(), place(Liste::Images, k)));
        }
        for (k, f) in b.folders.iter().enumerate() {
            v.push((f.id.clone(), place(Liste::Dossiers, k)));
        }
    }
    v
}

/// Ce qu'un geste touche, lu en avant : ce que chaque édition nomme, ou ce qui est aux rangs qu'elle dit. Le projet avance.
fn touches(geste: &Transaction, projet: &mut Project) -> BTreeSet<String> {
    let mut noms = BTreeSet::new();
    for e in &geste.edits {
        match e {
            Edit::Image { slot, .. } => {
                noms.extend(
                    [&slot.before, &slot.after]
                        .into_iter()
                        .flatten()
                        .map(|i| i.id.clone()),
                );
            }
            Edit::Annotation { slot, .. } => {
                noms.extend(
                    [&slot.before, &slot.after]
                        .into_iter()
                        .flatten()
                        .map(|a| a.id().to_string()),
                );
            }
            Edit::Folder { slot, .. } => {
                noms.extend(
                    [&slot.before, &slot.after]
                        .into_iter()
                        .flatten()
                        .map(|f| f.id.clone()),
                );
            }
            Edit::Board { slot } => {
                for b in [&slot.before, &slot.after].into_iter().flatten() {
                    let mut seul = Project::new("seul");
                    seul.boards = vec![(**b).clone()];
                    noms.extend(tous(&seul).into_iter().map(|(id, _)| id));
                }
            }
            Edit::Translation {
                board,
                images,
                annotations,
                folders,
                bouts,
                ..
            } => {
                let b = projet.boards.iter().find(|b| b.id == *board).expect("là");
                noms.extend(images.iter().map(|r| b.images[*r as usize].id.clone()));
                noms.extend(folders.iter().map(|r| b.folders[*r as usize].id.clone()));
                let rangs = annotations.iter().chain(bouts.iter().map(|(r, _)| r));
                noms.extend(rangs.map(|r| b.annotations[*r as usize].id().to_string()));
            }
            _ => {}
        }
        assert!(e.apply(projet), "le geste se rejoue");
    }
    noms
}

/// Un geste au hasard.
fn un_geste(s: &mut Store, h: &mut Hasard, n: usize) {
    let boards: Vec<String> = s.project.boards.iter().map(|b| b.id.clone()).collect();
    let b = boards[h.sous(boards.len())].clone();
    let la: Vec<(String, Place)> = tous(&s.project)
        .into_iter()
        .filter(|(_, p)| p.0 == b)
        .collect();
    let un = |h: &mut Hasard, l: Liste| {
        let v: Vec<&String> = la
            .iter()
            .filter(|(_, p)| p.1 == l)
            .map(|(id, _)| id)
            .collect();
        (!v.is_empty()).then(|| v[h.sous(v.len())].clone())
    };
    let (x, y) = (h.sous(900) as f64, h.sous(900) as f64);
    match h.sous(14) {
        0 | 1 => s.add_annotation(&b, Annotation::text(format!("t{n}"), x, y, "un")),
        2 => s.add_image(&b, BoardImage::new(format!("i{n}"), x, y, 10.0, 10.0)),
        3 if boards.len() < 5 => {
            s.create_folder(&b, CanvasFolder::new(format!("d{n}"), "d", ""));
        }
        4 => {
            if let (Some(de), Some(a)) = (un(h, Liste::Annotations), un(h, Liste::Images)) {
                let mut f = Annotation::arrow(format!("f{n}"), x, y, y, x);
                if let Annotation::Arrow {
                    source_id,
                    target_id,
                    ..
                } = &mut f
                {
                    (*source_id, *target_id) = (Some(de), Some(a));
                }
                s.add_annotation(&b, f);
            }
        }
        5 => {
            if let Some(id) = un(h, Liste::Annotations) {
                s.remove_annotations(&b, &[&id]);
            }
        }
        6 => {
            if let Some(id) = un(h, Liste::Images) {
                s.remove_images(&b, &[&id]);
            }
        }
        7 if h.sous(3) == 0 => {
            if let Some(id) = un(h, Liste::Dossiers) {
                s.remove_folders(&b, &[&id]);
            }
        }
        8 | 9 => {
            s.set_selected_annotation_ids(un(h, Liste::Annotations).into_iter().collect());
            s.set_selected_image_ids(un(h, Liste::Images).into_iter().collect());
            s.selected_folder_ids = un(h, Liste::Dossiers)
                .into_iter()
                .collect::<Vec<_>>()
                .into();
            s.move_selected(&b, 7.0, 3.0);
        }
        10 => {
            if let Some(id) = un(h, Liste::Annotations) {
                s.update_annotation(&b, &id, |a| {
                    if let Annotation::Text { text, .. } = a {
                        *text = format!("mot {n}");
                    }
                });
            }
        }
        11 | 12 => {
            for _ in 0..=h.sous(4) {
                s.undo();
            }
        }
        _ => {
            for _ in 0..=h.sous(3) {
                s.redo();
            }
        }
    }
}

/// **Remonté depuis la fin, chaque nœud est là où il était, et chaque geste qui le touche se dit** — effacé, rendu, déplacé
/// avec d'autres, emporté avec son tableau : des parties au hasard, contre le rejeu en avant.
#[test]
fn suivre_1_en_remontant_comme_en_avant() {
    let (mut renaissances, mut deplaces) = (0, 0);
    for graine in 0..40 {
        let mut h = Hasard::de(graine);
        let mut s = Store::new("u");
        let depart = s.project.clone();
        for n in 0..160 {
            un_geste(&mut s, &mut h, n);
        }
        let gestes = s.journal.prendre_les_ecrits();
        let mut projet = depart;
        let mut etats = vec![tous(&projet)];
        let mut dits = Vec::new();
        for g in &gestes {
            dits.push(touches(g, &mut projet));
            etats.push(tous(&projet));
        }
        assert_eq!(etats.last(), Some(&tous(&s.project)));
        deplaces += gestes
            .iter()
            .flat_map(|g| &g.edits)
            .filter(|e| matches!(e, Edit::Translation { .. }))
            .count();
        let noms: BTreeSet<String> = dits.iter().flatten().cloned().collect();
        for id in &noms {
            let mut suivi = Suivi::de(&s.project, id);
            let mut absences = 0;
            for k in (0..gestes.len()).rev() {
                let etait = suivi.places.is_empty();
                assert_eq!(
                    suivi.remonter(&gestes[k]),
                    dits[k].contains(id),
                    "graine {graine}, « {id} », geste {k}"
                );
                let mut places = suivi.places.clone();
                places.sort_by_key(|p| (p.0.clone(), p.2));
                let mut la: Vec<Place> = etats[k]
                    .iter()
                    .filter(|(n, _)| n == id)
                    .map(|(_, p)| p.clone())
                    .collect();
                la.sort_by_key(|p| (p.0.clone(), p.2));
                assert_eq!(places, la, "graine {graine}, « {id} », avant le geste {k}");
                absences += usize::from(!etait && suivi.places.is_empty());
            }
            renaissances += usize::from(absences > 1);
        }
    }
    assert!(
        renaissances > 50 && deplaces > 200,
        "{renaissances} renaissances, {deplaces} déplacements"
    );
}

/// **Posé ailleurs avant d'être retiré d'ici**, dans le même geste : il ne se perd pas.
#[test]
fn suivre_2_change_de_tableau_dans_un_geste() {
    let t = || Annotation::text("t", 0.0, 0.0, "un");
    let case = |board: &str, slot| Edit::Annotation {
        board: board.into(),
        slot,
    };
    let mut geste = Transaction::default();
    geste.push(case("b", Slot::inserted(0, t())));
    geste.push(case("a", Slot::removed(2, t())));
    let mut suivi = Suivi {
        id: "t".into(),
        places: vec![("b".into(), Liste::Annotations, 0)],
    };
    assert!(suivi.remonter(&geste));
    assert_eq!(suivi.places, [("a".to_string(), Liste::Annotations, 2)]);
}
