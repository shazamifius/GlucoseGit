//! **CONTOUR-1 — donner un contour, ou un halo, à ce qui est choisi** (fiche 709). La forme et l'extinction s'écrivent chacune dans
//! son champ ([`crate::types::Contour`]) ; l'appelant en fait un geste, comme pour la couleur.

use super::Store;
use crate::types::{Annotation, Contour};

/// Ce qu'un choix change autour d'un texte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entourage {
    Contour(Contour),
    /// Rend le contour au réglage : plus personne ne l'a choisi.
    Libre,
    Halo(bool),
}

impl Entourage {
    /// Ce texte l'a-t-il déjà ? **Un texte nu n'a pas de halo à régler** : rien n'est tracé que la lueur pourrait suivre.
    fn sans_objet(self, a: &Annotation) -> bool {
        match self {
            Self::Contour(c) => a.contour_choisi() == Some(c),
            Self::Libre => !a.tour().choisi,
            Self::Halo(h) => a.tour().contour == Contour::Nu || a.tour().halo == h,
        }
    }

    fn poser(self, a: &mut Annotation) {
        match self {
            Self::Contour(c) => a.poser_le_contour(Some(c)),
            Self::Libre => a.poser_le_contour(None),
            Self::Halo(h) => a.poser_le_halo(h),
        }
    }
}

impl Store {
    /// Les textes choisis : ce qui a un contour.
    pub fn textes_choisis(&self) -> Vec<&Annotation> {
        self.annotations_choisies(Annotation::a_un_contour)
    }

    /// Ce choix changerait-il quelque chose ?
    pub fn peut_entourer(&self, voulu: Entourage) -> bool {
        self.textes_choisis().iter().any(|a| !voulu.sans_objet(a))
    }

    /// **Aucun texte de ce document ne porte de contour ni de halo choisi** : un Glucose d'avant la 55 le lit encore.
    pub fn sans_un_contour(&self) -> bool {
        let mut noeuds = self.project.boards.iter().flat_map(|b| &b.annotations);
        noeuds.all(|a| !a.a_un_contour() || a.reserve().est_vide())
    }

    /// Entoure ainsi chaque texte choisi ; rend combien ont changé.
    pub fn entourer_la_selection(&mut self, voulu: Entourage) -> usize {
        let board = self.project.active_board_id.clone();
        let ids: Vec<String> = (self.textes_choisis().iter())
            .filter(|a| !voulu.sans_objet(a))
            .map(|a| a.id().to_string())
            .collect();
        for id in &ids {
            self.update_annotation(&board, id, |a| voulu.poser(a));
        }
        ids.len()
    }
}

#[cfg(test)]
#[path = "contours_tests.rs"]
mod tests;
