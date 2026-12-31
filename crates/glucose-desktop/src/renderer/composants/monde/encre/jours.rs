//! **Quand, dans l'histoire du document** (fiche 681) : la force d'un texte dit combien de jours d'écriture l'ont suivi.
//!
//! Le temps d'un document est celui où l'on y écrit. Une année sans l'ouvrir ne le fait pas pâlir : il se rouvre comme on l'a
//! laissé, et la première phrase qu'on y ajoute n'éteint pas le reste d'un coup. Aujourd'hui n'entre nulle part ici.
//!
//! **Un vieux texte n'est pas un texte mort** : le plus ancien garde la moitié de la lumière du plus neuf. La courbe d'exposition
//! du nuanceur est concave et part de zéro : la moitié de la lumière qui entre rend plus de la moitié de celle qui sort.

use super::Ecrits;
use crate::plateforme::heure::minuit;
use glucose_core::types::{Annotation, Board};

/// Ce que garde le texte le plus ancien de la lumière du plus neuf.
const PLANCHER: f32 = 0.5;

/// **Les jours où l'on a écrit ce que ce tableau montre** : leurs minuits, en millisecondes, le dernier jour d'abord.
#[derive(Debug, Default, PartialEq)]
pub(in crate::renderer) struct Jours(Vec<i64>);

impl Jours {
    /// Ceux de ce tableau. Un texte retiré n'y compte plus.
    pub fn du(board: &Board, ecrits: Ecrits<'_>) -> Self {
        let Some(ecrits) = ecrits else {
            return Self::default();
        };
        let textes = (board.annotations_avec_rang())
            .map(|(_, a)| a)
            .filter(|a| matches!(a, Annotation::Text { .. }));
        Self::de(textes.filter_map(|a| Some(ecrits.get(a.id())?.le)))
    }

    /// Ceux de ces instants. Du plus neuf au plus ancien, l'horloge n'est lue qu'une fois par jour écrit, pas une fois par texte.
    fn de(instants: impl Iterator<Item = i64>) -> Self {
        let mut instants: Vec<i64> = instants.collect();
        instants.sort_unstable_by(|a, b| b.cmp(a));
        let mut jours: Vec<i64> = Vec::new();
        for t in instants {
            if jours.last().is_none_or(|debut| t < *debut) {
                let secondes = u64::try_from(t.div_euclid(1000)).unwrap_or(0);
                let debut = i64::try_from(minuit(secondes)).unwrap_or(0) * 1000;
                jours.push(debut.min(t));
            }
        }
        Self(jours)
    }

    /// **La force d'un texte écrit à cet instant** : pleine le dernier jour où l'on a écrit, puis de moins en moins vite vers son
    /// plancher. Sans date, il est d'avant l'histoire, donc plus ancien que tout ce qu'elle connaît ; sans histoire du tout, rien
    /// ne se compare, et tout est plein.
    pub fn force(&self, instant: Option<i64>) -> f32 {
        let suivants = instant.map_or(self.0.len(), |t| self.0.partition_point(|d| *d > t));
        PLANCHER + (1.0 - PLANCHER) / (1.0 + (1.0 + suivants as f32).log2())
    }
}

#[cfg(test)]
mod tests;
