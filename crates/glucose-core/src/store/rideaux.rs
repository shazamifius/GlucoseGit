//! **Les rideaux d'une membrane** (fiche 277, Mary : « toute l'origine de pourquoi on fait un focal
//! avec les membranes ») : un canevas qu'on n'atteint que depuis le focus de sa membrane.
//!
//! Le modèle vient de Glucose Tauri (MEMB-3, `curtain_model`) : une membrane porte ses rideaux
//! (`MembraneCurtain`), chacun son propriétaire, sa visibilité, ses parts de l'écran (0,1 replié,
//! 0,9 déployé — le « 1/10e » de Mary) et **son tableau** (`board_id`). Ce tableau n'est pas un
//! onglet (`racines`) et vit tant que sa membrane vit (BOARDS-1 : `atteints` le suit depuis le
//! tableau qui la porte) ; retirer la membrane l'emporte dans le même geste.

use super::journal::{Edit, Slot};
use super::Store;
use crate::curtain_model::{create_curtain, CurtainOwner};
use crate::error::{CoreError, CoreResult};
use crate::types::{Annotation, Board};

/// Les tableaux des rideaux des membranes de ce tableau : ce qu'on atteint par elles (BOARDS-1).
pub(super) fn rideaux_du_tableau(tableau: &Board) -> impl Iterator<Item = &str> {
    tableau
        .annotations
        .iter()
        .flat_map(|a| match a {
            Annotation::Membrane { curtains, .. } => curtains.as_slice(),
            _ => &[],
        })
        .filter_map(|c| c.board_id.as_deref())
}

impl Store {
    /// **Les rideaux de cette membrane** : l'identifiant de chacun et celui de son tableau, dans
    /// leur ordre ; ceux sans tableau (des notes de Tauri) n'y sont pas.
    pub fn rideaux_de(&self, membrane: &str) -> Vec<(&str, &str)> {
        let curtains = self
            .project
            .boards
            .iter()
            .find_map(|b| match b.annotation(membrane) {
                Some(Annotation::Membrane { curtains, .. }) => Some(curtains),
                _ => None,
            });
        (curtains.into_iter().flatten())
            .filter_map(|c| Some((c.id.as_str(), c.board_id.as_deref()?)))
            .collect()
    }

    /// **La membrane dont ce tableau est un rideau** : le tableau qui la porte, et elle.
    pub fn membrane_du_rideau(&self, tableau: &str) -> Option<(&str, &str)> {
        self.project.boards.iter().find_map(|b| {
            b.annotations.iter().find_map(|a| match a {
                Annotation::Membrane { id, curtains, .. }
                    if curtains
                        .iter()
                        .any(|c| c.board_id.as_deref() == Some(tableau)) =>
                {
                    Some((b.id.as_str(), id.as_str()))
                }
                _ => None,
            })
        })
    }

    /// **Crée un rideau à cette membrane**, à `proprietaire`, avec son tableau neuf, en un geste
    /// qu'un `Ctrl+Z` retire en entier ; rend l'identifiant du tableau. Privé, et seul son
    /// propriétaire l'écrit (les défauts de Tauri, `create_curtain`).
    pub fn creer_un_rideau(
        &mut self,
        membrane: &str,
        proprietaire: CurtainOwner,
        instant: i64,
    ) -> CoreResult<String> {
        let (porteur, i) = (self.project.boards.iter())
            .find_map(|b| {
                let i = b.annotations.iter().position(|a| a.id() == membrane)?;
                matches!(b.annotations[i], Annotation::Membrane { .. }).then(|| (b.id.clone(), i))
            })
            .ok_or_else(|| CoreError::AnnotationNotFound(membrane.to_string()))?;
        let (rideau_id, tableau_id) = (self.generate_id("curtain"), self.generate_id("board"));
        let mut rideau = create_curtain(rideau_id, proprietaire, instant);
        rideau.board_id = Some(tableau_id.clone());
        let tableau = Board::new(&tableau_id, "Rideau");
        let at = self.project.boards.len();
        self.project.boards.push(tableau.clone());
        let mut edits = vec![Edit::Board {
            slot: Slot::inserted(at, tableau),
        }];
        if let Some(b) = self.project.boards.iter_mut().find(|b| b.id == porteur) {
            let avant = b.annotations[i].clone();
            if let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] {
                curtains.push(rideau);
            }
            edits.push(Edit::Annotation {
                board: porteur,
                slot: Slot::changed(i, avant, b.annotations[i].clone()),
            });
        }
        self.record_as_one_gesture(edits);
        Ok(tableau_id)
    }
}

#[cfg(test)]
mod tests;
