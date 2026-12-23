//! **La porte d'un rideau personnel** : la membrane où il vit. Les autres ont la membrane sans savoir qu'il y est ; s'ils la
//! retirent, il ne doit ni disparaître, ni se montrer.

use crate::store::journal::reste_ici::rideaux_personnels;
use crate::store::journal::{Edit, Slot, Transaction};
use crate::store::Store;
use crate::types::{Annotation, MembraneCurtain, Project};
use std::collections::HashSet;

/// Une membrane qui porte des rideaux, et le tableau où elle est.
pub(in crate::store) type Porte = (String, Annotation);

/// Celles d'un document.
pub(in crate::store) fn portes_de(p: &Project) -> Vec<Porte> {
    let notes = (p.boards.iter()).flat_map(|b| b.annotations.iter().map(|a| (b.id.clone(), a)));
    (notes.filter(|(_, a)| porte_un_rideau(a)))
        .map(|(b, a)| (b, a.clone()))
        .collect()
}

/// Celles que ces éditions retirent.
pub(super) fn portes_perdues(tx: &Transaction) -> Vec<Porte> {
    let mut perdues: Vec<Porte> = Vec::new();
    for e in &tx.edits {
        match e {
            Edit::Annotation { board, slot } if slot.after.is_none() => {
                perdues.extend(slot.before.iter().map(|a| (board.clone(), (**a).clone())));
            }
            Edit::Board { slot } if slot.after.is_none() => {
                if let Some(b) = &slot.before {
                    perdues.extend(b.annotations.iter().map(|a| (b.id.clone(), a.clone())));
                }
            }
            _ => {}
        }
    }
    perdues.retain(|(_, a)| porte_un_rideau(a));
    perdues
}

fn porte_un_rideau(a: &Annotation) -> bool {
    rideaux_personnels(std::iter::once(a), None)
        .next()
        .is_some()
}

impl Store {
    /// **Un autre a retiré la membrane où vit mon rideau personnel** : elle revient, avec lui seul. Sans elle, plus rien ne
    /// dirait que son tableau est personnel : il deviendrait un onglet, et partirait chez tous.
    ///
    /// Retirée par moi, elle emporte le tableau de son rideau : il n'y a rien à rendre.
    pub(in crate::store) fn reposer_mes_portes(&mut self, perdues: Vec<Porte>) {
        let moi = self.proprietaire.clone();
        let (mut edits, mut revenues) = (Vec::new(), Vec::new());
        for (tableau, mut note) in perdues {
            let notes = || self.project.boards.iter().flat_map(|b| &b.annotations);
            let encore: HashSet<&str> = (rideaux_personnels(notes(), None))
                .map(|c| c.id.as_str())
                .collect();
            let tableaux: HashSet<&str> =
                self.project.boards.iter().map(|b| b.id.as_str()).collect();
            let sans_porte = |c: &MembraneCurtain| {
                !encore.contains(c.id.as_str())
                    && c.board_id.as_deref().is_some_and(|t| tableaux.contains(t))
            };
            let miens: Vec<MembraneCurtain> =
                (rideaux_personnels(std::iter::once(&note), moi.as_deref()))
                    .filter(|c| sans_porte(c))
                    .cloned()
                    .collect();
            let Annotation::Membrane { curtains, .. } = &mut note else {
                continue;
            };
            if miens.is_empty() {
                continue;
            }
            curtains.clone_from(&miens);
            revenues.push(note.id().to_string());
            edits.extend(self.rendre_la_porte(&tableau, note, miens));
        }
        if edits.is_empty() {
            return;
        }
        if let Some(p) = self.partage.as_mut() {
            p.portes_reposees.append(&mut revenues);
        }
        self.ecrire_hors_de_la_pile(edits);
    }

    /// La membrane elle-même — ou, si celui qui l'avait retirée l'a déjà rendue, mes rideaux dans la sienne. Son tableau a pu
    /// partir avec elle : le premier l'accueille.
    fn rendre_la_porte(
        &mut self,
        tableau: &str,
        note: Annotation,
        miens: Vec<MembraneCurtain>,
    ) -> Option<Edit> {
        let boards = &mut self.project.boards;
        for b in boards.iter_mut() {
            let Some(i) = b.annotations.iter().position(|a| a.id() == note.id()) else {
                continue;
            };
            let avant = b.annotations[i].clone();
            let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] else {
                return None;
            };
            curtains.extend(miens);
            return Some(Edit::Annotation {
                board: b.id.clone(),
                slot: Slot::changed(i, avant, b.annotations[i].clone()),
            });
        }
        let ou = boards.iter().position(|b| b.id == tableau).unwrap_or(0);
        let b = boards.get_mut(ou)?;
        b.annotations.push(note.clone());
        Some(Edit::Annotation {
            board: b.id.clone(),
            slot: Slot::inserted(b.annotations.len() - 1, note),
        })
    }
}
