//! **Rapatrier les rideaux personnels partis avant PARTAGE-3** (🐞 137, fiche 374).
//!
//! Avant la règle, le tableau d'un rideau personnel partait dans la salle comme le reste : ceux de
//! la salle en gardent une copie, sous le même nom. Le retirer de chez eux sans le perdre ici,
//! c'est **lui donner un nom neuf** : son contenu passe dans un tableau neuf (d'ici : il ne part
//! pas), la fiche du rideau le nomme, et l'ancien est retiré — un retrait qui part, puisque plus
//! aucun rideau ne le nomme. Un seul geste, ordinaire : il s'enregistre, se relit, et `Ctrl+Z` le
//! défait ici sans rien renvoyer (le tableau rendu est de nouveau celui d'un rideau personnel).

use super::journal::reste_ici::{rideaux_personnels, tableaux_d_ici};
use super::journal::{Edit, Slot};
use super::Store;
use crate::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};

impl Store {
    /// **Donne un nom neuf au tableau de chacun de mes rideaux personnels que la salle connaît**
    /// (`partis`), et à ceux qu'on ouvre depuis lui ; retire les anciens. Rend combien de tableaux
    /// ont été rapatriés.
    pub fn rapatrier_mes_rideaux(&mut self, partis: &HashSet<String>) -> usize {
        let moi = self.proprietaire.clone();
        let ici = tableaux_d_ici(&self.project, moi.as_deref());
        let mut a_renommer: Vec<String> = ici.intersection(partis).cloned().collect();
        a_renommer.sort();
        if a_renommer.is_empty() {
            return 0;
        }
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
        edits.extend(self.renommer_dans_les_fiches(&neufs, moi.as_deref()));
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
        a_renommer.len()
    }

    /// La fiche de chacun de mes rideaux personnels nomme le tableau neuf.
    fn renommer_dans_les_fiches(
        &mut self,
        neufs: &HashMap<String, String>,
        moi: Option<&str>,
    ) -> Vec<Edit> {
        let mut edits = Vec::new();
        for b in &mut self.project.boards {
            for (i, note) in b.annotations.iter_mut().enumerate() {
                let a_moi = rideaux_personnels(std::iter::once(&*note), moi)
                    .any(|c| c.board_id.as_ref().is_some_and(|t| neufs.contains_key(t)));
                if !a_moi {
                    continue;
                }
                let avant = note.clone();
                if let Annotation::Membrane { curtains, .. } = note {
                    for c in curtains.iter_mut() {
                        let neuf = c.board_id.as_ref().and_then(|t| neufs.get(t));
                        if let Some(n) = neuf.filter(|_| moi.is_none_or(|m| c.owner_id == m)) {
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
