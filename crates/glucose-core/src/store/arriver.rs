//! **Ce qui arrive ensemble se pose sans rien recouvrir** (🐞 363) : des fichiers déposés, un texte collé, une photo
//! partagée. Chacun naissait au point du geste, décalé de vingt-huit unités du précédent : deux longs textes tombaient l'un
//! sur l'autre, et sur les membranes d'à côté.
//!
//! **Un lot est un bloc** : ses nœuds se rangent en colonnes, dans l'ordre où ils sont donnés, et le bloc se pose au point
//! du geste. Un seul bloc, une seule recherche : dix fichiers restent ensemble, quand dix places cherchées une à une les
//! sèmeraient dans les trous d'un tableau plein.
//!
//! **Le point décide de la membrane**, comme la main qui lâche ([`Store::deposer_sous`]) :
//! - dans une membrane, le bloc lui appartient, à la place libre la plus proche parmi ce qu'elle contient ; l'étirée et la
//!   classique grandissent et poussent, la minimisée garde son cadre ;
//! - hors de toute membrane, le bloc reste libre, à la place libre la plus proche : ce qui était là ne bouge pas.
//!
//! Le geste est à l'appelant : le même `Ctrl+Z` retire tout, et ramène ce qui a été poussé.

use super::agents::Maison;
use super::Store;
use crate::geometry::Rect;
use crate::layout::colonnes::{disposer, Bloc, Marges};
use crate::membrane_space::MARGE_DE_MEMBRANE;
use crate::types::{Annotation, Id};

/// Un écart entre deux nœuds ; rien autour : le bloc n'est pas une membrane.
const MARGES: Marges = Marges {
    ecart: MARGE_DE_MEMBRANE,
    titre: MARGE_DE_MEMBRANE,
};

/// **Où en est un tableau** avant qu'on y pose : ce qui s'y ajoute ensuite est ce qui arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jusque {
    photos: usize,
    annotations: usize,
    dossiers: usize,
}

impl Store {
    /// Ce que ce tableau porte déjà.
    pub fn jusque_la(&self, board_id: &str) -> Jusque {
        let compte = self.board(board_id);
        Jusque {
            photos: compte.map_or(0, |b| b.images.len()),
            annotations: compte.map_or(0, |b| b.annotations.len()),
            dossiers: compte.map_or(0, |b| b.folders.len()),
        }
    }

    /// **Les nœuds posés depuis**, chaque sorte dans l'ordre de sa pose. Une flèche n'a pas de place à elle.
    pub fn arrives_depuis(&self, board_id: &str, avant: Jusque) -> Vec<Id> {
        let Some(b) = self.board(board_id) else {
            return Vec::new();
        };
        let photos = b.images.iter().skip(avant.photos).map(|i| i.id.clone());
        let annotations = (b.annotations.iter().skip(avant.annotations))
            .filter(|a| a.rect().is_some())
            .map(|a| a.id().to_string());
        let dossiers = b.folders.iter().skip(avant.dossiers);
        photos
            .chain(annotations)
            .chain(dossiers.map(|d| d.id.clone()))
            .collect()
    }

    /// **Choisit tout ce qui vient d'arriver** (🐞 500) : chaque pose choisit son nœud à la place du précédent, et de vingt photos
    /// posées d'un coup, il ne restait que la dernière.
    pub fn choisir_ce_qui_arrive(&mut self, board_id: &str, ids: &[Id]) {
        self.clear_selection();
        for id in ids {
            let (photo, dossier) = (self.board(board_id)).map_or((false, false), |b| {
                (b.image(id).is_some(), b.dossier(id).is_some())
            });
            match (photo, dossier) {
                (true, _) => self.select_image(id.clone(), true),
                (_, true) => self.select_folder(id.clone(), true),
                _ => self.select_annotation(id.clone(), true),
            }
        }
    }

    /// **Installe ce qui vient d'arriver à `point`** : ces nœuds, le premier posé là où le geste le voulait, prennent leur
    /// membrane et leur place. Le bloc approche `proportion` (largeur sur hauteur) ; `dessous`, s'il est dit, va sous tous les autres — la phrase
    /// qui accompagne des photos. Rend vrai si le bloc a dû quitter le point demandé.
    pub fn installer(
        &mut self,
        board_id: &str,
        ids: &[Id],
        dessous: Option<&Id>,
        (point, proportion): ((f64, f64), f64),
    ) -> bool {
        // Ce qui prend la place d'un nœud habite déjà chez lui ([`Store::poser_chez`]).
        // Un long texte lâché dans une minimisée n'y naît pas : son centre tombe dehors. Il y entre ensuite, et la loi du dépôt
        // garderait ce **centre** sous la main : à l'échelle du dedans, il partait hors du cadre. Il y entre par son coin.
        let mut entre = None;
        let chez = match self.chez_encore_la(board_id) {
            Some(m) => Some(m),
            None => {
                let m = self.membrane_sous_le_point(board_id, point).map(|m| m.0);
                let premier = ids.iter().chain(dessous).next();
                entre = (m.as_ref())
                    .filter(|m| {
                        premier.is_some_and(|id| self.maison_de(board_id, id).as_ref() != Some(m))
                    })
                    .and_then(|m| self.dans_la_membrane(board_id, m, point));
                self.deposer_sous(board_id, &tous(ids, dessous), point);
                m
            }
        };
        let Some(coin) = entre.or_else(|| self.coin_du_bloc(board_id, &tous(ids, dessous))) else {
            return false;
        };
        let Some((places, bloc)) = self.en_bloc(board_id, (ids, dessous), coin, proportion) else {
            return false;
        };
        let bougent: Vec<&str> = places.iter().map(|(id, _)| id.as_str()).collect();
        let place = match &chez {
            Some(m) => self.place_dedans(board_id, m, bloc, &bougent),
            None => (self.place_libre(board_id, bloc, Maison::Aucune, &bougent))
                .map(|p| Rect::new(p.x, p.y, bloc.width, bloc.height)),
        };
        let Ok(place) = place else {
            return false;
        };
        let (dx, dy) = (place.left - bloc.left, place.top - bloc.top);
        for (id, vers) in &places {
            self.mettre_en(board_id, id, (vers.left + dx, vers.top + dy));
        }
        if chez.is_some() {
            self.etirer_autour(board_id, &tous(ids, dessous), &mut Vec::new());
        }
        (dx, dy) != (0.0, 0.0)
    }

    /// **Le coin demandé** : celui du premier arrivé, là où sa pose l'a mis. Un texte y naît par son coin, une photo par
    /// son centre ; né dans une minimisée, ou à la place d'un nœud, il est déjà dans le cadre du dedans.
    fn coin_du_bloc(&self, board_id: &str, ids: &[Id]) -> Option<(f64, f64)> {
        (ids.iter())
            .find_map(|id| self.boite_a_deplacer(board_id, id).ok())
            .map(|boite| (boite.left, boite.top))
    }

    /// La place de chacun dans le bloc qui part de ce coin, et la boîte du bloc.
    fn en_bloc(
        &self,
        board_id: &str,
        (ids, dessous): (&[Id], Option<&Id>),
        (gauche, haut): (f64, f64),
        proportion: f64,
    ) -> Option<(Vec<(Id, Rect)>, Rect)> {
        let boite = |id: &Id| self.boite_a_deplacer(board_id, id).ok();
        let enfants: Vec<Bloc> = (ids.iter())
            .filter_map(|id| Some((id, boite(id)?)))
            .map(|(id, r)| Bloc {
                id: id.clone(),
                largeur: r.width,
                hauteur: r.height,
                enfants: Vec::new(),
                titree: false,
            })
            .collect();
        let mut places: Vec<(Id, Rect)> = Vec::new();
        if !enfants.is_empty() {
            let racine = Bloc {
                id: String::new(),
                largeur: 0.0,
                hauteur: 0.0,
                enfants,
                titree: false,
            };
            places = disposer(&racine, proportion, MARGES).split_off(1);
            for (_, r) in &mut places {
                r.left += gauche - MARGES.ecart;
                r.top += haut - MARGES.titre;
            }
        }
        if let Some((id, r)) = dessous.and_then(|id| Some((id, boite(id)?))) {
            let bas = (places.iter())
                .map(|(_, r)| r.bottom() + MARGES.ecart)
                .fold(haut, f64::max);
            places.push((id.clone(), Rect::new(gauche, bas, r.width, r.height)));
        }
        let bloc = (places.iter().map(|(_, r)| *r)).reduce(|a, b| a.union(b))?;
        Some((places, bloc))
    }

    /// Met ce nœud en ce point ; il y est déjà, rien ne s'écrit.
    fn mettre_en(&mut self, board_id: &str, id: &str, (x, y): (f64, f64)) {
        let Ok(la) = self.boite_a_deplacer(board_id, id) else {
            return;
        };
        let (dx, dy) = (x - la.left, y - la.top);
        if (dx, dy) == (0.0, 0.0) {
            return;
        }
        if self.image(board_id, id).is_some() {
            self.update_image(board_id, id, |i| {
                i.x += dx;
                i.y += dy;
            });
        } else if self.project.annotation(board_id, id).is_some() {
            self.update_annotation(board_id, id, |a: &mut Annotation| a.translate(dx, dy));
        } else {
            self.update_folder(board_id, id, |d| {
                d.x += dx;
                d.y += dy;
            });
        }
    }
}

fn tous(ids: &[Id], dessous: Option<&Id>) -> Vec<Id> {
    ids.iter().chain(dessous).cloned().collect()
}

#[cfg(test)]
#[path = "arriver_tests.rs"]
mod tests;
