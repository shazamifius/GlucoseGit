//! **ORDONNER-3 — un rangement cherche sa place** (fiche 227). Le tiroir Ordonner pose ses images
//! en bloc depuis le coin de celles qu'il range ; sans choix, il range tout le tableau. Le bloc
//! tombait où il tombait : sur les textes, à cheval sur les membranes — vu au pilote le 29/11, les
//! images rangées recouvraient le texte d'accueil.
//!
//! Désormais le bloc part de là, et glisse à la place libre la plus proche — **la loi de PLACE-1**
//! (fiche 185), celle de tout ce qu'une IA pose, maintenant celle de la main aussi. Ses images ne
//! gênent pas (elles bougent) ; tout le reste, si. Le bloc garde sa forme : seul son coin change.
//!
//! **Sa membrane** : des images d'une même membrane y restent, et elle grandit pour elles (sans
//! grandir sur un voisin : la place est choisie pour). Des images sans membrane restent sans
//! membrane — ranger n'est pas déposer. Des membranes mêlées : le bloc va où il tombe, et chaque
//! image appartient à celle qui la contient (MEMB-1).

use super::agents::Maison;
use super::Store;
use crate::geometry::Rect;

/// Une place nouvelle : l'image, son centre, sa taille.
pub type Place = (String, f64, f64, f64, f64);

impl Store {
    /// **Pose les images à ces places**, le bloc glissé à sa place libre (`chercher` : non pour les
    /// zones d'un gabarit, qui sont déjà leur place), en un seul geste annulable.
    pub fn poser_le_rangement(&mut self, board_id: &str, places: &[Place], chercher: bool) {
        let (dx, dy, membrane) = if chercher {
            self.vers_la_place_libre(board_id, places)
        } else {
            (0.0, 0.0, Some(None))
        };
        self.begin_live_edit();
        self.mutate_board_layout(board_id, |board| {
            for (id, x, y, width, height) in places {
                if let Some(img) = board.images.iter_mut().find(|i| &i.id == id) {
                    (img.x, img.y) = (x + dx, y + dy);
                    (img.width, img.height) = (*width, *height);
                }
            }
        });
        let bloc = bloc_de(places).map(|r| Rect::new(r.left + dx, r.top + dy, r.width, r.height));
        match (membrane, bloc) {
            (Some(Some(m)), Some(bloc)) => {
                let _ = self.agrandir_la_membrane_pour(board_id, &m, bloc);
            }
            (None, _) => {
                let ids = places.iter().map(|p| p.0.clone()).collect();
                self.deposer_la(board_id, ids);
            }
            _ => {}
        }
        self.end_live_edit();
    }

    /// Le vecteur qui porte le bloc à sa place libre, et sa membrane : `Some(Some(m))` une même
    /// membrane, `Some(None)` aucune, `None` des membranes mêlées.
    fn vers_la_place_libre(
        &self,
        board_id: &str,
        places: &[Place],
    ) -> (f64, f64, Option<Option<String>>) {
        let membrane = self.membrane_commune(board_id, places);
        let Some(bloc) = bloc_de(places) else {
            return (0.0, 0.0, membrane);
        };
        let maison = match &membrane {
            Some(Some(m)) => Maison::Dite(m),
            Some(None) => Maison::Aucune,
            None => Maison::OuIlTombe,
        };
        let bougent: Vec<&str> = places.iter().map(|p| p.0.as_str()).collect();
        match self.place_libre(board_id, bloc, maison, &bougent) {
            Ok(p) => (p.x - bloc.left, p.y - bloc.top, membrane),
            Err(_) => (0.0, 0.0, membrane),
        }
    }

    /// La membrane de toutes ces images, si elles en ont une même — ou aucune toutes.
    fn membrane_commune(&self, board_id: &str, places: &[Place]) -> Option<Option<String>> {
        let mut membranes = (places.iter())
            .filter_map(|p| self.image(board_id, &p.0))
            .map(|i| i.membrane_id.clone());
        let premiere = membranes.next()?;
        membranes.all(|m| m == premiere).then_some(premiere)
    }
}

/// La boîte de toutes ces places, chacune ancrée en son centre.
fn bloc_de(places: &[Place]) -> Option<Rect> {
    (places.iter())
        .map(|(_, x, y, w, h)| Rect::new(x - w / 2.0, y - h / 2.0, *w, *h))
        .reduce(|a, b| a.union(b))
}

#[cfg(test)]
#[path = "ordonner_tests.rs"]
mod tests;
