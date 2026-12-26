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
use super::cadre::encre_de;
use super::choix::Choix;
use super::journal::{Etiquette, Placeur};
use super::membranes::{est_une_membrane, Emport};
use super::pousser::{a_l_origine, pousser_les_voisins, Boite};
use super::Store;
use crate::geometry::Rect;
use crate::types::Annotation;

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
                self.faire_grandir(board_id, &m, bloc);
            }
            (None, _) => {
                let ids = places.iter().map(|p| p.0.clone()).collect();
                self.deposer_la(board_id, ids);
            }
            _ => {}
        }
        self.end_live_edit_etiquete(Etiquette::Place(Placeur::Trier));
    }

    /// **Les membranes qu'« Ordonner » range** : celles de la sélection, sans celles qu'une autre
    /// membrane sélectionnée emporte déjà avec elle.
    pub fn membranes_a_ranger(&self, board_id: &str) -> Vec<String> {
        let Some(board) = self.board(board_id) else {
            return Vec::new();
        };
        let choisies: Vec<&Annotation> = (board.annotations.iter())
            .filter(|a| {
                est_une_membrane(a) && self.selected_annotation_ids.iter().any(|s| s == a.id())
            })
            .collect();
        let emportee = |a: &Annotation| {
            let mut parent = a.membrane_id();
            for _ in 0..board.annotations.len() {
                let Some(p) = parent else { return false };
                if choisies.iter().any(|c| c.id() == p) {
                    return true;
                }
                parent =
                    (board.annotations.iter().find(|x| x.id() == p)).and_then(|x| x.membrane_id());
            }
            false
        };
        (choisies.iter().filter(|a| !emportee(a)))
            .map(|a| a.id().to_string())
            .collect()
    }

    /// **Range ces membranes entre elles** (🐞 59) : chacune garde sa taille, son contenu la suit —
    /// et les bouts des flèches qui s'y accrochent —, en un seul geste annulable. Rend combien
    /// de membranes ont changé de place.
    pub fn ranger_les_membranes(
        &mut self,
        board_id: &str,
        ids: &[String],
        ecart: f64,
        colonnes: usize,
    ) -> usize {
        let Some(board) = self.board(board_id) else {
            return 0;
        };
        let boites: Vec<(String, Rect)> = (ids.iter())
            .filter_map(|id| {
                let a = board.annotations.iter().find(|a| a.id() == id)?;
                Some((id.clone(), a.rect()?))
            })
            .collect();
        let places = crate::layout::ranger_les_boites(&boites, ecart, colonnes);
        let mut translations = Vec::new();
        for ((id, x, y), (_, r)) in places
            .iter()
            .map(|p| (p, boites.iter().find(|b| b.0 == p.0)))
            .filter_map(|(p, b)| Some((p, b?)))
        {
            let delta = (x - r.left, y - r.top);
            if delta == (0.0, 0.0) {
                continue;
            }
            let emport = Emport::de(board, &[], std::slice::from_ref(id));
            if let Some(t) = self.translation_de(board_id, &emport, &Choix::default(), delta) {
                translations.push(t);
            }
        }
        let combien = translations.len();
        for (id, delta) in self.pousses_par_le_bloc(board_id, ids, &places, &boites) {
            let emport = self.board(board_id).map(|b| match id {
                Pousse::Image(i) => Emport::de(b, &[i], &[]),
                Pousse::Noeud(a) => Emport::de(b, &[], &[a]),
            });
            let t = emport
                .and_then(|e| self.translation_de(board_id, &e, &Choix::default(), (0.0, delta)));
            translations.extend(t);
        }
        self.begin_live_edit();
        for t in translations {
            if t.apply(&mut self.project) {
                self.record_as_one_gesture(vec![t]);
            }
        }
        self.end_live_edit_etiquete(Etiquette::Place(Placeur::Trier));
        combien
    }

    /// **La poussée** (🐞 59) : la loi de tout ce qui grandit ([`pousser_les_voisins`]), le bloc
    /// rangé déroulé depuis son bord haut — ce qui, à son niveau (même membrane, non emporté), est
    /// sous ce bord et dans sa largeur descend sous lui (+ `ECART` au plus), et pousse à son tour ;
    /// une photo verrouillée ne bouge pas (🐞 78). Rend, pour chacun, de combien il descend.
    fn pousses_par_le_bloc(
        &self,
        board_id: &str,
        ids: &[String],
        places: &[(String, f64, f64)],
        avant: &[(String, Rect)],
    ) -> Vec<(Pousse, f64)> {
        let Some(board) = self.board(board_id) else {
            return Vec::new();
        };
        // L'encre, pas la boîte (🐞 167) : le titre d'une membrane rangée fait partie du bloc.
        let titre = |id: &str| {
            (board.annotations.iter().find(|a| a.id() == id)).and_then(|a| a.titre_de_membrane())
        };
        let Some(bloc) = (places.iter())
            .filter_map(|(id, x, y)| {
                let r = avant.iter().find(|b| &b.0 == id)?.1;
                Some(encre_de(Rect::new(*x, *y, r.width, r.height), titre(id)))
            })
            .reduce(|a, b| a.union(b))
        else {
            return Vec::new();
        };
        let parent = (board.annotations.iter())
            .find(|a| a.id() == ids[0])
            .and_then(|a| a.membrane_id());
        let emportes = Emport::de(board, &[], ids);
        let depart = a_l_origine(board, &[]);
        let voisins: Vec<(usize, Rect)> = (depart.iter().enumerate())
            .filter(|(_, a)| a.membrane_id() == parent && !a.mur() && !emportes.contient(a.id()))
            .filter_map(|(rang, a)| Some((rang, encre_de(a.rect()?, a.titre()))))
            .collect();
        let bord_haut = Rect {
            height: 0.0,
            ..bloc
        };
        let noeuds = board.annotations.len();
        (pousser_les_voisins(&voisins, bord_haut, bloc).into_iter())
            .filter_map(|(rang, neuve)| {
                let id = depart[rang].id().to_string();
                let qui = if rang < noeuds {
                    Pousse::Noeud(id)
                } else {
                    Pousse::Image(id)
                };
                Some((
                    qui,
                    neuve.top - encre_de(depart[rang].rect()?, depart[rang].titre()).top,
                ))
            })
            .collect()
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

/// Un nœud que la poussée fait descendre : une image, ou une annotation.
enum Pousse {
    Image(String),
    Noeud(String),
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
