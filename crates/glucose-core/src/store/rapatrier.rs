//! **Rapatrier les rideaux personnels partis avant PARTAGE-3** (🐞 137, fiche 374 ; 🐞 145, fiche
//! 380).
//!
//! Avant la règle, le tableau d'un rideau personnel partait dans la salle comme le reste, et sa
//! fiche avec sa membrane : ceux de la salle en gardent une copie, sous le même nom. Les retirer de
//! chez eux sans rien perdre ici, c'est **leur donner un nom neuf** : le contenu passe dans un
//! tableau neuf (d'ici : il ne part pas), la fiche prend un identifiant neuf et nomme ce tableau ;
//! l'ancien tableau est retiré (plus aucun rideau ne le nomme : le retrait part), l'ancienne fiche
//! aussi (son squelette part, `reste_ici`). Un seul geste, ordinaire : il s'enregistre, se relit,
//! et `Ctrl+Z` le défait ici sans rien renvoyer de ce qu'ils contiennent.

use super::journal::reste_ici::{rideaux_personnels, tableaux_d_ici};
use super::journal::{Edit, Slot};
use super::Store;
use crate::types::{Annotation, Board, Project};
use std::collections::{HashMap, HashSet};

impl Store {
    /// **Donne un nom neuf à chacun de mes rideaux personnels que la salle connaît** (`connus` :
    /// les identifiants de leurs fiches et de leurs tableaux qu'elle a), au tableau qu'elle a et à
    /// ceux qu'on ouvre depuis lui ; retire les anciens. Rend combien de rideaux ont été rapatriés.
    pub fn rapatrier_mes_rideaux(&mut self, connus: &HashSet<String>) -> usize {
        let moi = self.proprietaire.clone();
        let ici = tableaux_d_ici(&self.project, moi.as_deref());
        let mut a_renommer: Vec<String> = ici.intersection(connus).cloned().collect();
        a_renommer.sort();
        let notes = self.project.boards.iter().flat_map(|b| &b.annotations);
        let fiches: Vec<String> = (rideaux_personnels(notes, moi.as_deref()))
            .filter(|c| {
                let tableau = c.board_id.as_ref();
                connus.contains(&c.id) || tableau.is_some_and(|t| a_renommer.contains(t))
            })
            .map(|c| c.id.clone())
            .collect();
        if fiches.is_empty() && a_renommer.is_empty() {
            return 0;
        }
        let fiches: HashMap<String, String> = (fiches.into_iter())
            .map(|id| (id, self.generate_id("curtain")))
            .collect();
        let neufs: HashMap<String, String> = (a_renommer.iter())
            .map(|id| (id.clone(), self.generate_id("board")))
            .collect();
        let mut edits = Vec::new();
        for ancien in &a_renommer {
            let Some(b) = self.project.boards.iter().find(|b| b.id == *ancien) else {
                continue;
            };
            let mut neuf: Board = b.clone();
            neuf.id.clone_from(&neufs[ancien]);
            for dossier in &mut neuf.folders {
                if let Some(n) = neufs.get(&dossier.child_board_id) {
                    dossier.child_board_id.clone_from(n);
                }
            }
            edits.push(Edit::Board {
                slot: Slot::inserted(self.project.boards.len(), neuf.clone()),
            });
            self.project.boards.push(neuf);
        }
        edits.extend(self.renommer_dans_les_fiches((&neufs, &fiches), moi.as_deref()));
        for ancien in &a_renommer {
            if let Some(i) = self.project.boards.iter().position(|b| b.id == *ancien) {
                let b = self.project.boards.remove(i);
                edits.push(Edit::Board {
                    slot: Slot::removed(i, b),
                });
            }
        }
        if let Some(n) = neufs.get(&self.project.active_board_id).cloned() {
            let avant = std::mem::replace(&mut self.project.active_board_id, n.clone());
            edits.push(Edit::ActiveBoard {
                whole: super::journal::Whole::new(avant, n),
            });
        }
        self.record_as_one_gesture(edits);
        fiches.len()
    }

    /// Chacune de mes fiches à rapatrier prend son identifiant neuf, et nomme le tableau neuf.
    fn renommer_dans_les_fiches(
        &mut self,
        (neufs, fiches): (&HashMap<String, String>, &HashMap<String, String>),
        moi: Option<&str>,
    ) -> Vec<Edit> {
        let mut edits = Vec::new();
        for b in &mut self.project.boards {
            for (i, note) in b.annotations.iter_mut().enumerate() {
                let a_moi = rideaux_personnels(std::iter::once(&*note), moi)
                    .any(|c| fiches.contains_key(&c.id));
                if !a_moi {
                    continue;
                }
                let avant = note.clone();
                if let Annotation::Membrane { curtains, .. } = note {
                    let miens = curtains
                        .iter_mut()
                        .filter(|c| moi.is_none_or(|m| c.owner_id == m));
                    for c in miens {
                        let Some(id) = fiches.get(&c.id) else {
                            continue;
                        };
                        c.id.clone_from(id);
                        if let Some(n) = c.board_id.as_ref().and_then(|t| neufs.get(t)) {
                            c.board_id = Some(n.clone());
                        }
                    }
                }
                edits.push(Edit::Annotation {
                    board: b.id.clone(),
                    slot: Slot::changed(i, avant, note.clone()),
                });
            }
        }
        edits
    }
}

/// **Mes fiches, telles qu'ici, dans les documents de la salle** (🐞 145) : chaque fiche d'un de
/// mes rideaux personnels, dans sa membrane, là où elle est ici — la salle ne l'a pas (elle ne
/// part plus) ou en garde une copie d'avant la règle, que la fusion ne doit pas prendre pour un
/// retrait ou un changement. Ajoute à `connus` celles que la salle (le premier document) avait.
pub(super) fn mes_fiches_telles_qu_ici(
    ici: &Project,
    moi: Option<&str>,
    documents: &mut [&mut Project],
    connus: &mut HashSet<String>,
) {
    for note in ici.boards.iter().flat_map(|b| &b.annotations) {
        let Annotation::Membrane {
            curtains: ceux_d_ici,
            ..
        } = note
        else {
            continue;
        };
        let miens: Vec<&str> = (rideaux_personnels(std::iter::once(note), moi))
            .map(|c| c.id.as_str())
            .collect();
        for (j, c) in (ceux_d_ici.iter().enumerate()).filter(|(_, c)| miens.contains(&&*c.id)) {
            for (k, doc) in documents.iter_mut().enumerate() {
                let membrane = (doc.boards.iter_mut())
                    .flat_map(|b| b.annotations.iter_mut())
                    .find(|a| a.id() == note.id());
                let Some(Annotation::Membrane { curtains, .. }) = membrane else {
                    continue;
                };
                match curtains.iter_mut().find(|d| d.id == c.id) {
                    Some(d) => {
                        if k == 0 {
                            connus.insert(c.id.clone());
                        }
                        d.clone_from(c);
                    }
                    None => curtains.insert(j.min(curtains.len()), c.clone()),
                }
            }
        }
    }
}
