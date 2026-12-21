//! **Les hauteurs que montrent les textes, écrites dans une copie qu'on jette** (🐞 204, fiche 444).
//! Le bureau les mesure (lui seul a les polices) ; ici, on les pose, sans toucher au document.

use crate::types::{Annotation, Board, Project};
use std::borrow::Cow;
use std::collections::HashMap;

impl Board {
    /// Donne à chaque texte nommé par `montrees` cette hauteur ; les autres nœuds ne bougent pas.
    pub fn poser_les_hauteurs(&mut self, montrees: &HashMap<String, f64>) {
        for a in &mut self.annotations {
            if let Annotation::Text { id, height, .. } = a {
                if let Some(h) = montrees.get(id.as_str()) {
                    *height = Some(*h);
                }
            }
        }
    }

    /// Le bas du plus bas de ses textes — `None` s'il n'en a pas.
    pub fn bas_des_textes(&self) -> Option<f64> {
        (self.annotations.iter())
            .filter(|a| matches!(a, Annotation::Text { .. }))
            .filter_map(Annotation::rect)
            .map(|r| r.bottom())
            .reduce(f64::max)
    }
}

impl Project {
    /// **Ce document, chaque tableau à la hauteur que `montrees` en mesure** — lui-même, sans copie,
    /// quand tous ses textes montrent déjà leur boîte.
    pub fn avec_les_hauteurs(
        &self,
        montrees: impl Fn(&Board) -> HashMap<String, f64>,
    ) -> Cow<'_, Project> {
        let mut vu = Cow::Borrowed(self);
        for (rang, tableau) in self.boards.iter().enumerate() {
            let hauteurs = montrees(tableau);
            if !hauteurs.is_empty() {
                vu.to_mut().boards[rang].poser_les_hauteurs(&hauteurs);
            }
        }
        vu
    }
}
