//! **Le pas du monde** (🐞 355) : le plus petit écart qu'un nombre distingue encore au bord du monde, deux milliardièmes de
//! pixel. Calculé, pas choisi.
//!
//! Deux appareils qui glissent le même nœud chacun de son côté ajoutent les deux mêmes vecteurs dans un ordre différent, et
//! `x + a + b` ne vaut pas toujours `x + b + a` à la dernière décimale. Deux moitiés y répondent :
//!
//! * **ce qui naît tombe juste** : un nœud posé et le vecteur d'une main qui glisse sont des multiples du pas. Entre eux, dans le monde, toute
//!   addition est exacte, quel que soit l'ordre ;
//! * **deux places à moins d'un pas sont la même**, là où l'on compare ([`meme_valeur`], [`Project::garder_les_decimales_de`]) :
//!   les nœuds d'avant gardent leurs décimales. Ce qui s'écrit ne change jamais pour cela : une version d'avant, dans la même
//!   salle, finit au même endroit que celle-ci.

use super::MONDE;
use crate::types::{Annotation, BoardImage, CanvasFolder, Project};
use std::any::Any;
use std::collections::HashMap;

/// Une puissance de deux : diviser et multiplier par elle est exact.
pub const PAS: f64 = MONDE * f64::EPSILON;

/// Le multiple du pas le plus proche.
pub fn au_pas(v: f64) -> f64 {
    (v / PAS).round() * PAS
}

/// **Le vecteur d'une main qui glisse.** Pas celui d'un nœud qui va à une place dite : la différence entre les deux places,
/// arrondie, l'y ferait arriver à côté.
pub(crate) fn vecteur((dx, dy): (f64, f64)) -> (f64, f64) {
    (au_pas(dx), au_pas(dy))
}

/// **La même valeur** : égale, ou un nombre à moins d'un pas.
pub fn meme_valeur<T: PartialEq + 'static>(a: &T, b: &T) -> bool {
    let nombre = |v: &T| (v as &dyn Any).downcast_ref::<f64>().copied();
    a == b || (nombre(a).zip(nombre(b))).is_some_and(|(a, b)| (a - b).abs() < PAS)
}

/// Ce qu'un déplacement déplace.
pub(crate) trait Place: Clone + PartialEq {
    fn nom(&self) -> &str;
    fn coordonnees(&mut self) -> Vec<&mut f64>;

    /// Il naît sur le pas.
    fn tomber_juste(&mut self) {
        for v in self.coordonnees() {
            *v = au_pas(*v);
        }
    }

    /// Ses coordonnées à moins d'un pas de celles d'ici prennent celles d'ici, au bit près.
    fn garder_les_decimales_de(&mut self, ici: &Self) {
        if self == ici {
            return;
        }
        let mut ici = ici.clone();
        let (miennes, siennes) = (self.coordonnees(), ici.coordonnees());
        if miennes.len() != siennes.len() {
            return;
        }
        for (a, b) in miennes.into_iter().zip(siennes) {
            if meme_valeur(a, b) {
                *a = *b;
            }
        }
    }
}

impl Place for BoardImage {
    fn nom(&self) -> &str {
        &self.id
    }
    fn coordonnees(&mut self) -> Vec<&mut f64> {
        vec![&mut self.x, &mut self.y]
    }
}

impl Place for CanvasFolder {
    fn nom(&self) -> &str {
        &self.id
    }
    fn coordonnees(&mut self) -> Vec<&mut f64> {
        vec![&mut self.x, &mut self.y]
    }
}

impl Place for Annotation {
    fn nom(&self) -> &str {
        self.id()
    }
    fn coordonnees(&mut self) -> Vec<&mut f64> {
        match self {
            Self::Text { x, y, .. } | Self::Sticky { x, y, .. } | Self::Membrane { x, y, .. } => {
                vec![x, y]
            }
            Self::Arrow {
                x,
                y,
                x2,
                y2,
                waypoints,
                ..
            } => {
                let points = waypoints.iter_mut().flat_map(|p| [&mut p.x, &mut p.y]);
                [x, y, x2, y2].into_iter().chain(points).collect()
            }
        }
    }
}

fn une_liste<T: Place>(la: &mut [T], ici: &[T]) {
    let ici: HashMap<&str, &T> = ici.iter().map(|e| (e.nom(), e)).collect();
    for e in la {
        if let Some(i) = ici.get(e.nom()).copied() {
            e.garder_les_decimales_de(i);
        }
    }
}

impl Project {
    /// **Un nœud qui n'a bougé que d'une décimale n'a pas bougé** : ce document garde alors la place qu'il a ici, au bit près.
    /// Comparés ensuite, les deux sont égaux : rouvrir un canevas partagé n'écrit rien et n'envoie rien.
    pub(crate) fn garder_les_decimales_de(&mut self, ici: &Project) {
        for b in &mut self.boards {
            let Some(i) = ici.boards.iter().find(|i| i.id == b.id) else {
                continue;
            };
            une_liste(&mut b.images, &i.images);
            une_liste(&mut b.annotations, &i.annotations);
            une_liste(&mut b.folders, &i.folders);
        }
    }
}

#[cfg(test)]
#[path = "pas_tests.rs"]
mod tests;
