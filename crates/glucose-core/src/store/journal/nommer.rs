//! **Un geste, nommé pour partir** (CLIENT-1) : un déplacement ne garde que des rangs, et chez un autre les rangs diffèrent.
//!
//! **Chaque déplacement se nomme avec les rangs de son moment** (🐞 370, fiche 592). Il se nommait avec ceux de la fin du geste :
//! un geste qui déplace un nœud puis en retire un — une photo glissée et lâchée sur un dossier — nommait les voisins de ceux
//! qu'il avait bougés, et les deux canevas différaient sans rien dire.

use super::partage::{Deplacement, EditionPartagee, GestePartage, Nomme};
use super::{Edit, Slot, Transaction};
use crate::types::{Board, Project};
use std::collections::HashMap;

/// Les noms d'un tableau, dans l'ordre de ses rangs.
#[derive(Default)]
struct Noms {
    images: Vec<String>,
    annotations: Vec<String>,
    dossiers: Vec<String>,
}

impl Noms {
    fn de(b: &Board) -> Self {
        fn noms<T: Nomme>(liste: &[T]) -> Vec<String> {
            liste.iter().map(|e| e.nom().to_string()).collect()
        }
        Self {
            images: noms(&b.images),
            annotations: noms(&b.annotations),
            dossiers: noms(&b.folders),
        }
    }
}

/// Remonte d'une édition : ce qu'elle a posé n'y était pas, ce qu'elle a retiré y était.
fn remonter<T: Nomme>(noms: &mut Vec<String>, slot: &Slot<T>) {
    match (&slot.before, &slot.after) {
        (None, Some(_)) if slot.index < noms.len() => {
            noms.remove(slot.index);
        }
        (Some(parti), None) if slot.index <= noms.len() => {
            noms.insert(slot.index, parti.nom().to_string());
        }
        _ => {}
    }
}

impl Transaction {
    /// Porte-t-elle un déplacement, qui ne garde que des rangs ?
    pub(crate) fn deplace(&self) -> bool {
        (self.edits.iter()).any(|e| matches!(e, Edit::Translation { .. }))
    }

    /// **Le geste à partager**, nommé en remontant depuis l'état du projet qui le suit. L'onglet regardé reste à soi.
    pub fn a_partager(&self, projet: &Project) -> GestePartage {
        // Presque aucun geste n'en déplace : les noms d'un tableau ne se lisent que s'il en a besoin.
        let mut tableaux: HashMap<String, Noms> = HashMap::new();
        for e in &self.edits {
            if let Edit::Translation { board, .. } = e {
                if let Some(b) = projet.boards.iter().find(|b| b.id == *board) {
                    tableaux.entry(board.clone()).or_insert_with(|| Noms::de(b));
                }
            }
        }
        let mut editions: Vec<EditionPartagee> = Vec::with_capacity(self.edits.len());
        for e in self.edits.iter().rev() {
            match e {
                Edit::ActiveBoard { .. } => continue,
                Edit::Image { board, slot } => {
                    if let Some(n) = tableaux.get_mut(board) {
                        remonter(&mut n.images, slot);
                    }
                }
                Edit::Annotation { board, slot } => {
                    if let Some(n) = tableaux.get_mut(board) {
                        remonter(&mut n.annotations, slot);
                    }
                }
                Edit::Folder { board, slot } => {
                    if let Some(n) = tableaux.get_mut(board) {
                        remonter(&mut n.dossiers, slot);
                    }
                }
                // Un tableau retiré après qu'on y a déplacé des nœuds : il portait ce que le geste a retiré.
                Edit::Board { slot } => {
                    if let Some(b) = slot.before.as_deref() {
                        tableaux.insert(b.id.clone(), Noms::de(b));
                    }
                }
                _ => {}
            }
            editions.push(nommer(e, &tableaux));
        }
        editions.reverse();
        GestePartage { editions }
    }
}

fn nommer(edit: &Edit, tableaux: &HashMap<String, Noms>) -> EditionPartagee {
    let Edit::Translation {
        board,
        delta,
        images,
        annotations,
        folders,
        bouts,
    } = edit
    else {
        return EditionPartagee::Telle(edit.clone());
    };
    let aucun = Noms::default();
    let n = tableaux.get(board).unwrap_or(&aucun);
    let aux = |noms: &[String], rangs: &[u32]| -> Vec<String> {
        (rangs.iter())
            .filter_map(|&i| noms.get(i as usize).cloned())
            .collect()
    };
    let bouts = (bouts.iter())
        .filter_map(|&(i, q)| Some((n.annotations.get(i as usize)?.clone(), q)))
        .collect();
    EditionPartagee::Deplacement(Deplacement {
        board: board.clone(),
        delta: *delta,
        images: aux(&n.images, images),
        annotations: aux(&n.annotations, annotations),
        bouts,
        folders: aux(&n.dossiers, folders),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Annotation;

    /// **Un geste qui déplace puis retire nomme ceux qu'il a déplacés**, pas ceux qui ont pris leur rang.
    #[test]
    fn nommer_370_un_deplacement_garde_les_rangs_de_son_moment() {
        let mut p = Project::new("x");
        let board = p.boards[0].id.clone();
        let note = |id: &str| Annotation::text(id, 0.0, 0.0, id);
        p.boards[0].annotations = vec![note("m"), note("a"), note("b"), note("c")];
        let geste = Transaction {
            edits: vec![
                Edit::Annotation {
                    board: board.clone(),
                    slot: Slot::inserted(0, note("neuf")),
                },
                Edit::Translation {
                    board: board.clone(),
                    delta: (5.0, 0.0),
                    images: Vec::new(),
                    annotations: vec![2, 3],
                    folders: Vec::new(),
                    bouts: Vec::new(),
                },
                Edit::Annotation {
                    board: board.clone(),
                    slot: Slot::removed(1, note("m")),
                },
            ],
        };
        assert!(geste.apply(&mut p));
        let part = geste.a_partager(&p);
        assert!(matches!(&part.editions[1],
            EditionPartagee::Deplacement(d) if d.annotations == ["a", "b"]));
        assert_eq!(part.editions.len(), 3);
    }
}
