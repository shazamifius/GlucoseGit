//! **Couper ne retire que ce que le lot porte vraiment** (🐞 503). La copie se prépare à côté : pendant ce temps, un texte a pu changer,
//! et une photo n'a pas pu se lire. Le lot porte l'ancien texte, ou un cadre sans image : les retirer perdrait le neuf, ou la photo.

use super::Store;
use crate::types::{Annotation, Project};

/// Ce qui se retire du tableau, et combien y reste.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub photos: Vec<String>,
    pub notes: Vec<String>,
    /// Les textes changés depuis la copie.
    pub changes: usize,
    /// Les photos dont le lot n'a pas les octets.
    pub illisibles: usize,
}

impl Store {
    /// Compare le lot à ce que le tableau montre maintenant. Un nœud déplacé entre-temps se retire : ce qu'il dit est dans le lot.
    pub fn ce_que_le_lot_porte(&self, board: &str, lot: &Project, absentes: &[String]) -> Part {
        let mut part = Part::default();
        let Some(ici) = self.board(board) else {
            return part;
        };
        for b in &lot.boards {
            for i in &b.images {
                match i
                    .cles_qui_voyagent()
                    .any(|c| absentes.iter().any(|a| a == c))
                {
                    true => part.illisibles += 1,
                    false => part.photos.push(i.id.clone()),
                }
            }
            for a in &b.annotations {
                let change = |la: &Annotation| la.own_text() != a.own_text();
                match ici.annotation(a.id()).is_some_and(change) {
                    true => part.changes += 1,
                    false => part.notes.push(a.id().to_string()),
                }
            }
        }
        part
    }
}
