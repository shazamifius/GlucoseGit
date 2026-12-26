//! **EMPILER — les images choisies en éventail** (l'« Empiler » de PureRef, PUREREF § 2 ; « plutôt
//! éventail ») : posées les unes sur les autres depuis le coin de la sélection, chacune un peu plus
//! bas et plus à droite que celle d'avant. On voit combien il y en a, et on attrape celle du dessous.
//!
//! **Le pas est une part de l'image recouverte**, pas une longueur : quelles que soient les tailles,
//! ce qui la suit commence plus bas et plus à droite, et lui laisse voir au moins
//! [`PART_QUI_DEPASSE`] d'elle-même. Un pas commun noierait une grande image sous un pas de timbre.
//!
//! **Décalées, pas tournées** : une image a déjà un angle, que la main lui a donné. Le changer le
//! perdrait, et « Distribuer », qui ne fait que déplacer, ne saurait pas le rendre.
//!
//! **L'ordre est celui où elles se tiennent**, de gauche à droite, comme « Distribuer en ligne » : la
//! première dessous, la dernière devant. L'aller et retour garde donc leur suite.

use super::super::journal::{Edit, Placeur, Slot};
use super::super::Store;
use super::{proche, Unite};
use crate::geometry::Rect;

/// Ce qu'une image montre d'elle-même au moins, sous toutes celles qui la suivent : un quart.
const PART_QUI_DEPASSE: f64 = 0.25;

impl Store {
    /// **Empiler changerait-il quelque chose ?** Deux images au moins, et l'éventail pas encore
    /// fait : sinon la palette ne le propose pas (APPLIQUE-1).
    pub fn peut_empiler_la_selection(&self, board_id: &str) -> bool {
        !self.eventail(board_id).is_empty()
    }

    /// **Empile les images choisies en éventail**, en un seul geste ; rend combien il en tient.
    pub fn empiler_la_selection(&mut self, board_id: &str) -> usize {
        let eventail = self.eventail(board_id);
        if eventail.is_empty() {
            return 0;
        }
        let ids: Vec<String> = eventail.iter().map(|(id, _)| id.clone()).collect();
        let deplacements: Vec<_> = eventail
            .into_iter()
            .map(|(id, delta)| (Unite::Image(id), delta))
            .collect();
        self.begin_live_edit();
        // L'ordre d'abord : un canevas partagé nomme un déplacement par les rangs d'après le geste.
        self.monter_dans_l_ordre(board_id, &ids);
        self.deplacer_les_unites(board_id, &deplacements, Placeur::Empiler);
        self.end_live_edit();
        ids.len()
    }

    /// **L'éventail** : les images, de celle du dessous à celle du dessus, et le vecteur qui mène
    /// chacune à sa place — rien s'il y en a moins de deux, ou si elles y sont déjà, dans l'ordre.
    fn eventail(&self, board_id: &str) -> Vec<(String, (f64, f64))> {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return Vec::new();
        };
        let mut images: Vec<(String, Rect)> = self
            .unites_a_aligner(b)
            .into_iter()
            .filter_map(|(unite, r)| match unite {
                Unite::Image(id) => Some((id, r)),
                Unite::Annotation(_) | Unite::Dossier(_) => None,
            })
            .collect();
        if images.len() < 2 {
            return Vec::new();
        }
        // Elles arrivent dans l'ordre de leur couche : trier ne change rien si la pile est faite.
        let couche: Vec<String> = images.iter().map(|(id, _)| id.clone()).collect();
        images.sort_by(|(_, a), (_, b)| a.left.total_cmp(&b.left).then(a.top.total_cmp(&b.top)));
        let mut en_place = images.iter().map(|(id, _)| id).eq(couche.iter());
        let coin = |cote: fn(&Rect) -> f64| {
            let cotes = images.iter().map(|(_, r)| cote(r));
            cotes.fold(f64::INFINITY, f64::min)
        };
        let mut ici = (coin(|r| r.left), coin(|r| r.top));
        // De la même part en largeur et en hauteur : recouverte à (1 − pas)², elle montre le reste.
        let pas = 1.0 - (1.0 - PART_QUI_DEPASSE).sqrt();
        let mut places = Vec::with_capacity(images.len());
        for (id, r) in images {
            en_place &= proche(ici.0, r.left) && proche(ici.1, r.top);
            places.push((id, (ici.0 - r.left, ici.1 - r.top)));
            ici = (ici.0 + r.width * pas, ici.1 + r.height * pas);
        }
        if en_place {
            return Vec::new();
        }
        places
    }

    /// **Ces images devant leur couche, dans cet ordre** : chacune retirée, puis reposée au bout —
    /// une image restée entre deux d'entre elles cacherait celle du dessous.
    fn monter_dans_l_ordre(&mut self, board_id: &str, ids: &[String]) {
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) else {
            return;
        };
        let mut slots = Vec::with_capacity(2 * ids.len());
        for id in ids {
            let Some(rang) = b.images.iter().position(|i| i.id == *id) else {
                continue;
            };
            let image = b.images.remove(rang);
            slots.push(Slot::removed(rang, image.clone()));
            slots.push(Slot::inserted(b.images.len(), image.clone()));
            b.images.push(image);
        }
        let edits = slots
            .into_iter()
            .map(|slot| Edit::Image {
                board: board_id.to_string(),
                slot,
            })
            .collect();
        self.record_as_one_gesture(edits);
    }
}

#[cfg(test)]
mod tests;
