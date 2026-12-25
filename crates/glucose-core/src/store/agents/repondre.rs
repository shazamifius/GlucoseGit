//! **Répondre à côté** (MCP-REPONDRE, demandé : *« un seul
//! geste qui pose ma réponse près de ta note, sans rien chevaucher, avec la flèche « réponse » »*) :
//! la place d'une réponse près du nœud auquel elle répond.

use super::place::{Maison, Voie};
use super::{Refus, ECART};
use crate::geometry::Rect;
use crate::store::Store;

/// **Où poser une réponse** : le coin haut gauche de sa boîte, et la membrane du nœud auquel elle
/// répond — elle y entre, et la membrane grandit pour elle.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceDeReponse {
    pub x: f64,
    pub y: f64,
    pub membrane: Option<String>,
}

impl Store {
    /// La boîte de ce nœud et sa membrane ; une flèche, là où son tracé se voit.
    fn ou_est(&self, board_id: &str, id: &str) -> Result<(Rect, Option<String>), Refus> {
        if let Some(r) = self.reperes(board_id)?.iter().find(|r| r.id == id) {
            return Ok((r.boite, r.membrane.map(str::to_string)));
        }
        let decrits = self.decrire_pour_un_agent(board_id)?;
        let fleche = decrits.into_iter().find(|d| d.id == id);
        (fleche.map(|d| (d.boite, d.membrane))).ok_or_else(|| Refus::NoeudInconnu(id.to_string()))
    }

    /// **La place libre la plus proche** d'une réponse de `taille` au nœud `cible` : à sa droite,
    /// dessous, à sa gauche ou au-dessus, glissée au-delà de chaque nœud qu'elle chevaucherait ;
    /// la plus proche des quatre, dans cet ordre à égalité (on lit de gauche à droite, de haut en
    /// bas). Les quatre, pas deux : le 27/11, à droite et dessous seulement, deux réponses sont
    /// tombées à 5 900 unités de sa note — une membrane de 6 000 de large à droite, une colonne
    /// pleine dessous, et le vide juste au-dessus. Elle habite la membrane de la cible, qui grandit
    /// pour elle sans rien recouvrir de neuf (la loi de toute pose, [`Store::place_libre`]).
    /// Aucune distance à régler : l'écart est celui de tout ce qu'une IA pose (`ECART`).
    pub fn place_pour_une_reponse(
        &self,
        board_id: &str,
        cible: &str,
        (l, h): (f64, f64),
    ) -> Result<PlaceDeReponse, Refus> {
        let (t, membrane) = self.ou_est(board_id, cible)?;
        let departs = [
            (Rect::new(t.right() + ECART, t.top, l, h), Voie::Droite),
            (Rect::new(t.left, t.bottom() + ECART, l, h), Voie::Dessous),
            (Rect::new(t.left - ECART - l, t.top, l, h), Voie::Gauche),
            (Rect::new(t.left, t.top - ECART - h, l, h), Voie::Dessus),
        ];
        let maison = membrane.as_deref().map_or(Maison::Aucune, Maison::Dite);
        let place = self.meilleure_place(board_id, departs, maison, &[])?;
        Ok(PlaceDeReponse {
            x: place.x,
            y: place.y,
            membrane,
        })
    }
}

#[cfg(test)]
#[path = "repondre_tests.rs"]
mod tests;
