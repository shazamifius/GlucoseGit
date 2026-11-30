//! **Le document cohérent** : ce que le singe vérifie après chaque geste (fiche 230).

use glucose_core::types::{Annotation, Board, Project};
use std::collections::{HashMap, HashSet};

/// **Le document est-il cohérent ?** Aucun identifiant deux fois dans un tableau ; chaque bout
/// de flèche nommé est un nœud de ce tableau ; les membranes forment un arbre.
pub(super) fn incoherence(p: &Project) -> Option<String> {
    for b in &p.boards {
        let mut vus = HashSet::new();
        let ids = b
            .annotations
            .iter()
            .map(Annotation::id)
            .chain(b.images.iter().map(|i| i.id.as_str()))
            .chain(b.folders.iter().map(|f| f.id.as_str()));
        for id in ids {
            if !vus.insert(id) {
                return Some(format!("« {id} » deux fois dans le tableau {}", b.id));
            }
        }
        for a in &b.annotations {
            if let Annotation::Arrow {
                source_id,
                target_id,
                ..
            } = a
            {
                for bout in [source_id, target_id].into_iter().flatten() {
                    if !vus.contains(bout.as_str()) {
                        return Some(format!("la flèche {} vise « {bout} », absent", a.id()));
                    }
                }
            }
        }
        if let Some(cycle) = cycle_de_membranes(b) {
            return Some(cycle);
        }
    }
    None
}

/// **Les membranes forment un arbre** (graine 328) : en remontant d'un nœud à sa membrane, puis
/// à celle qui la contient, on ne repasse jamais par la même. Un cycle — A dans B, B dans A —
/// faisait déborder la pile de tout ce qui descend l'arbre (`glucose_disposer`).
fn cycle_de_membranes(b: &Board) -> Option<String> {
    let parent: HashMap<&str, &str> = b
        .annotations
        .iter()
        .filter_map(|a| Some((a.id(), a.membrane_id()?)))
        .collect();
    for depart in parent.keys() {
        let (mut vus, mut ici) = (HashSet::new(), *depart);
        while let Some(&p) = parent.get(ici) {
            if !vus.insert(p) {
                return Some(format!(
                    "les membranes de « {depart} » tournent en rond (« {p} »)"
                ));
            }
            ici = p;
        }
    }
    None
}

#[test]
fn singe_230_un_cycle_de_membranes_est_incoherent() {
    let mut p = Project::new("cycle");
    let b = &mut p.boards[0];
    for (id, dans) in [("A", "B"), ("B", "A")] {
        let mut m = Annotation::membrane(id, 0.0, 0.0, 100.0, 100.0);
        if let Annotation::Membrane { membrane_id, .. } = &mut m {
            *membrane_id = Some(dans.into());
        }
        b.annotations.push(m);
    }
    assert!(incoherence(&p).is_some_and(|d| d.contains("tournent en rond")));
}
