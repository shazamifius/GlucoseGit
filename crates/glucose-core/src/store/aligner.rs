//! **ALIGNER — la sélection alignée sur un bord** (fiche 223) : `Ctrl+Gauche`, `Ctrl+Droite`,
//! `Ctrl+Haut`, `Ctrl+Bas`, comme PureRef ; le bord de la sélection le plus avancé de ce côté, comme
//! Figma, Illustrator et Miro — chaque nœud y vient, rien d'autre ne bouge.
//!
//! **Ce qui s'aligne** : chaque nœud choisi qui a une boîte — une image non verrouillée (sa boîte
//! tournée, celle que l'œil voit), un texte, un post-it, une membrane, un dossier —, sauf ce qu'une
//! membrane choisie emporte déjà : une membrane s'aligne avec son contenu, comme on la tire. Les
//! flèches suivent leurs bouts. **Un seul geste** à défaire, et le dépôt de chacun dans la membrane
//! où il tombe (MEMB-1), comme un cran poussé.

use super::membranes::{est_une_membrane, Emport};
use super::Store;
use crate::geometry::Rect;
use crate::store::choix::Choix;
use crate::types::Board;
use std::collections::HashSet;

/// **Le bord sur lequel s'aligner.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bord {
    Gauche,
    Droite,
    Haut,
    Bas,
}

/// Un nœud qui s'aligne : une image, une annotation ou un dossier, et sa boîte.
enum Unite {
    Image(String),
    Annotation(String),
    Dossier(String),
}

impl Bord {
    /// La coordonnée de ce bord de la boîte.
    fn de(self, r: &Rect) -> f64 {
        match self {
            Bord::Gauche => r.left,
            Bord::Droite => r.left + r.width,
            Bord::Haut => r.top,
            Bord::Bas => r.top + r.height,
        }
    }

    /// Le bord le plus avancé de ce côté, parmi ces valeurs.
    fn le_plus_avance(self, valeurs: impl Iterator<Item = f64>) -> Option<f64> {
        let premier = matches!(self, Bord::Gauche | Bord::Haut);
        valeurs.reduce(|a, b| if (b < a) == premier { b } else { a })
    }

    /// Le vecteur qui porte `depuis` sur `vers`, le long de l'axe de ce bord.
    fn vecteur(self, depuis: f64, vers: f64) -> (f64, f64) {
        match self {
            Bord::Gauche | Bord::Droite => (vers - depuis, 0.0),
            Bord::Haut | Bord::Bas => (0.0, vers - depuis),
        }
    }
}

impl Store {
    /// **L'alignement changerait-il quelque chose ?** Deux nœuds au moins, et l'un d'eux pas
    /// encore sur le bord : sinon la palette ne le propose pas (APPLIQUE-1).
    pub fn peut_aligner_la_selection(&self, board_id: &str, bord: Bord) -> bool {
        !self.alignement(board_id, bord).is_empty()
    }

    /// **Aligne la sélection sur ce bord**, en un seul geste ; rend combien de nœuds ont bougé.
    pub fn aligner_la_selection(&mut self, board_id: &str, bord: Bord) -> usize {
        let deplacements = self.alignement(board_id, bord);
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return 0;
        };
        let rien = Choix::default();
        let edits: Vec<_> = deplacements
            .iter()
            .filter_map(|(unite, delta)| {
                let dossier;
                let (emport, dossiers) = match unite {
                    Unite::Image(id) => (Emport::de(b, std::slice::from_ref(id), &[]), &rien),
                    Unite::Annotation(id) => (Emport::de(b, &[], std::slice::from_ref(id)), &rien),
                    Unite::Dossier(id) => {
                        dossier = Choix::from(vec![id.clone()]);
                        (Emport::default(), &dossier)
                    }
                };
                self.translation_de(board_id, &emport, dossiers, *delta)
            })
            .collect();
        let n = edits.len();
        if n == 0 {
            return 0;
        }
        self.begin_live_edit();
        for edit in &edits {
            edit.apply(&mut self.project);
        }
        self.record_as_one_gesture(edits);
        self.rattacher_la_selection(board_id);
        self.end_live_edit();
        n
    }

    /// **Ce que l'alignement déplacerait** : chaque nœud qui n'est pas déjà sur le bord, et son
    /// vecteur — rien s'il y a moins de deux nœuds.
    fn alignement(&self, board_id: &str, bord: Bord) -> Vec<(Unite, (f64, f64))> {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return Vec::new();
        };
        let unites = self.unites_a_aligner(b);
        if unites.len() < 2 {
            return Vec::new();
        }
        let Some(cible) = bord.le_plus_avance(unites.iter().map(|(_, r)| bord.de(r))) else {
            return Vec::new();
        };
        unites
            .into_iter()
            .filter(|(_, r)| bord.de(r) != cible)
            .map(|(u, r)| (u, bord.vecteur(bord.de(&r), cible)))
            .collect()
    }

    /// Les nœuds choisis qui s'alignent, chacun avec sa boîte.
    fn unites_a_aligner(&self, b: &Board) -> Vec<(Unite, Rect)> {
        let membranes: HashSet<&str> = b
            .annotations
            .iter()
            .filter(|a| est_une_membrane(a) && self.selected_annotation_ids.contains(a.id()))
            .map(|a| a.id())
            .collect();
        let emporte = |parent: Option<&str>| dans_une_membrane_choisie(b, parent, &membranes);
        let images = b.images.iter().filter(|i| {
            self.selected_image_ids.contains(&i.id)
                && !i.locked
                && !emporte(i.membrane_id.as_deref())
        });
        let annotations = b
            .annotations
            .iter()
            .filter(|a| self.selected_annotation_ids.contains(a.id()) && !emporte(a.membrane_id()));
        let dossiers = b
            .folders
            .iter()
            .filter(|f| self.selected_folder_ids.contains(&f.id));
        images
            .map(|i| (Unite::Image(i.id.clone()), i.bounds()))
            .chain(annotations.filter_map(|a| Some((Unite::Annotation(a.id().into()), a.rect()?))))
            .chain(dossiers.map(|f| (Unite::Dossier(f.id.clone()), f.rect())))
            .collect()
    }
}

/// **Une membrane choisie emporte-t-elle ce nœud ?** — sa membrane, ou l'une de celles qui la
/// contiennent. Une appartenance en boucle (un document abîmé) ne fait pas tourner.
fn dans_une_membrane_choisie<'a>(
    b: &'a Board,
    mut parent: Option<&'a str>,
    choisies: &HashSet<&str>,
) -> bool {
    let mut vues = HashSet::new();
    while let Some(m) = parent {
        if choisies.contains(m) {
            return true;
        }
        if !vues.insert(m) {
            return false;
        }
        parent = b
            .annotations
            .iter()
            .find(|a| a.id() == m)
            .and_then(|a| a.membrane_id());
    }
    false
}

#[cfg(test)]
#[path = "aligner_tests.rs"]
mod tests;
