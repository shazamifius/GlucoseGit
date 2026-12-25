//! **Suivre un nœud en remontant l'histoire** : de quels gestes il est fait.
//!
//! Un geste nomme les nœuds qu'il change, sauf un déplacement ([`Edit::Translation`]), qui n'en garde que le rang. Il faut
//! donc savoir quel rang avait le nœud à ce moment-là. En remontant depuis aujourd'hui, ce rang se suit seul : un élément posé
//! avant lui le recule d'un, un élément retiré l'avance d'un. Rien ne se rejoue, aucun état ne se tient.
//!
//! **On remonte jusqu'au premier geste, même passé sa naissance** : un nœud effacé puis rendu par `Ctrl+Z` renaît, et sa vraie
//! naissance est plus haut.

use super::{Edit, Slot, Transaction};
use crate::types::{Board, Project};

/// Les listes d'un tableau où vit un nœud.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Liste {
    Images,
    Annotations,
    Dossiers,
}

/// Où il est : son tableau, sa liste, son rang.
type Place = (String, Liste, usize);

/// **Un nœud, suivi du présent vers le passé** : un appel à [`remonter`](Self::remonter) par geste, du dernier au premier.
#[derive(Debug, Clone)]
pub struct Suivi {
    id: String,
    /// Vide avant sa naissance, et tant qu'il est effacé. Deux, le temps d'un geste qui le pose ailleurs avant de le retirer.
    places: Vec<Place>,
}

impl Suivi {
    /// Le nœud de ce nom, là où il est dans ce projet ; nulle part, s'il n'y est plus.
    pub fn de(projet: &Project, id: &str) -> Self {
        let mut suivi = Self {
            id: id.to_string(),
            places: Vec::new(),
        };
        for b in &projet.boards {
            suivi.entrer(b);
        }
        suivi
    }

    /// Son identifiant.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Il est quelque part, là où l'on en est de l'histoire.
    pub fn existe(&self) -> bool {
        !self.places.is_empty()
    }

    /// **Remonte d'un geste**, et dit s'il touchait ce nœud : posé, changé, déplacé, rangé devant ou derrière, retiré.
    pub fn remonter(&mut self, geste: &Transaction) -> bool {
        // Tous, sans s'arrêter au premier : chacun peut bouger son rang.
        let mut touche = false;
        for e in geste.edits.iter().rev() {
            touche |= self.defaire(e);
        }
        touche
    }

    fn defaire(&mut self, edit: &Edit) -> bool {
        match edit {
            Edit::Image { board, slot } => self.une_case(board, Liste::Images, slot, |i| &i.id),
            Edit::Annotation { board, slot } => {
                self.une_case(board, Liste::Annotations, slot, |a| a.id())
            }
            Edit::Folder { board, slot } => self.une_case(board, Liste::Dossiers, slot, |f| &f.id),
            Edit::Translation {
                board,
                images,
                annotations,
                folders,
                bouts,
                ..
            } => self.places.iter().any(|(b, liste, rang)| {
                let la = |rangs: &[u32]| rangs.iter().any(|r| *r as usize == *rang);
                b == board
                    && match liste {
                        Liste::Images => la(images),
                        Liste::Annotations => {
                            la(annotations) || bouts.iter().any(|(r, _)| *r as usize == *rang)
                        }
                        Liste::Dossiers => la(folders),
                    }
            }),
            Edit::Board { slot } => {
                let avant = self.places.len();
                if let Some(b) = &slot.after {
                    self.places.retain(|(tableau, ..)| *tableau != b.id);
                }
                let sorti = self.places.len() < avant;
                let entre = slot.before.as_ref().is_some_and(|b| self.entrer(b));
                sorti || entre
            }
            Edit::Panel { .. }
            | Edit::Zones { .. }
            | Edit::BoardName { .. }
            | Edit::Storyboard { .. }
            | Edit::Domain { .. }
            | Edit::Preset { .. }
            | Edit::ProjectName { .. }
            | Edit::ActiveBoard { .. }
            | Edit::BoardOrder { .. } => false,
        }
    }

    /// Défait une case : son « après » s'en va, son « avant » revient, au même rang.
    fn une_case<T>(
        &mut self,
        board: &str,
        liste: Liste,
        slot: &Slot<T>,
        cle: impl Fn(&T) -> &str,
    ) -> bool {
        let ici = |p: &Place| p.0 == board && p.1 == liste;
        let mut touche = false;
        if slot.after.is_some() {
            let avant = self.places.len();
            self.places.retain(|p| !(ici(p) && p.2 == slot.index));
            touche = self.places.len() < avant;
            for p in self.places.iter_mut().filter(|p| ici(p)) {
                p.2 -= usize::from(p.2 > slot.index);
            }
        }
        if let Some(avant) = &slot.before {
            for p in self.places.iter_mut().filter(|p| ici(p)) {
                p.2 += usize::from(p.2 >= slot.index);
            }
            if cle(avant) == self.id {
                self.places.push((board.to_string(), liste, slot.index));
                touche = true;
            }
        }
        touche
    }

    /// Ce tableau entre en scène : s'il porte le nœud, le voilà. `true` s'il le porte.
    fn entrer(&mut self, b: &Board) -> bool {
        let id = self.id.as_str();
        let trouve = [
            (
                Liste::Annotations,
                b.annotations.iter().position(|a| a.id() == id),
            ),
            (Liste::Images, b.images.iter().position(|i| i.id == id)),
            (Liste::Dossiers, b.folders.iter().position(|f| f.id == id)),
        ];
        let places = trouve
            .into_iter()
            .filter_map(|(liste, rang)| Some((b.id.clone(), liste, rang?)));
        let avant = self.places.len();
        self.places.extend(places);
        self.places.len() > avant
    }
}

#[cfg(test)]
#[path = "suivre_tests.rs"]
mod tests;
