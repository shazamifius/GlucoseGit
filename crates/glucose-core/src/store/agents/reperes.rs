//! **Où sont les nœuds, sans les lire** (🐞 340) : chercher une place ne demande que des boîtes. Décrire un
//! tableau ([`super::Decrit`]) copie chaque texte, chaque domaine, et trace chaque flèche : sur dix mille
//! nœuds, une seule pose le faisait plusieurs fois.

use super::{Refus, Sorte};
use crate::geometry::Rect;
use crate::store::Store;
use crate::types::Annotation;

/// Un nœud, réduit à ce qui dit sa place. Jamais une flèche : elle n'en prend aucune.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Repere<'a> {
    pub id: &'a str,
    pub sorte: Sorte,
    /// Telle qu'une IA la lit : un texte a sa hauteur montrée (🐞 203).
    pub boite: Rect,
    pub membrane: Option<&'a str>,
    /// Son rang de présentation : photos, annotations, dossiers.
    pub rang: u32,
    titree: bool,
}

impl Repere<'_> {
    /// Ce que l'œil en voit : sa boîte, et le titre d'une membrane (🐞 94).
    pub fn vue(&self) -> Rect {
        crate::membrane_titre::vue(self.boite, self.titree)
    }
}

impl Store {
    /// **Les repères d'un tableau**, dans l'ordre où une IA lit ses nœuds, sans les flèches.
    pub(super) fn reperes(&self, board_id: &str) -> Result<Vec<Repere<'_>>, Refus> {
        let b =
            (self.board(board_id)).ok_or_else(|| Refus::TableauInconnu(board_id.to_string()))?;
        let photos = b.images.iter().zip(0..).map(|(i, rang)| Repere {
            id: &i.id,
            sorte: Sorte::Photo,
            boite: i.rect(),
            membrane: i.membrane_id.as_deref(),
            rang,
            titree: false,
        });
        let premier = b.images.len() as u32;
        let annotations = b.annotations.iter().zip(premier..).filter_map(|(a, rang)| {
            let boite = a.rect()?;
            let titre = match a {
                Annotation::Membrane { text, .. } => text.as_deref(),
                _ => None,
            };
            Some(Repere {
                id: a.id(),
                sorte: Sorte::de(a),
                boite: match a {
                    Annotation::Text { .. } => self.telle_que_montree(a.id(), boite),
                    _ => boite,
                },
                membrane: a.membrane_id(),
                rang,
                titree: crate::membrane_titre::porte_un_titre(titre),
            })
        });
        let premier = premier + b.annotations.len() as u32;
        let dossiers = b.folders.iter().zip(premier..).map(|(f, rang)| Repere {
            id: &f.id,
            sorte: Sorte::Dossier,
            boite: f.rect(),
            membrane: None,
            rang,
            titree: false,
        });
        Ok(photos.chain(annotations).chain(dossiers).collect())
    }
}

#[cfg(test)]
#[path = "reperes_tests.rs"]
mod tests;
