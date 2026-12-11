//! **Qui est là** : un signe de vie venu en direct, et lui seul. Ce que la salle rejoue au rattrapage
//! porte la marque de séances finies, la sienne comprise : ses auteurs ne sont pas là (🐞 46).

use super::{CanevasPartage, Pair, SILENCE};
use crate::app::GlucoseApp;
use glucose_core::salle::lettre::Lettre;
use std::time::Instant;

impl CanevasPartage {
    /// Les autres qu'on a vus récemment, par leur nom.
    pub fn presents(&self) -> Vec<&Pair> {
        self.pairs
            .values()
            .filter(|p| p.vu.elapsed() < SILENCE)
            .collect()
    }

    /// La marque de chacun d'eux.
    pub(super) fn presents_par_marque(&self) -> impl Iterator<Item = &str> {
        let la = self.pairs.iter().filter(|(_, p)| p.vu.elapsed() < SILENCE);
        la.map(|(marque, _)| marque.as_str())
    }
}

impl GlucoseApp {
    pub(super) fn un_pair(&mut self, lettre: &Lettre) {
        let Some(cp) = self.lancement.agents.partage.as_mut() else {
            return;
        };
        if lettre.marque == cp.marque {
            return;
        }
        let pair = cp.pairs.entry(lettre.marque.clone()).or_insert(Pair {
            nom: lettre.nom.clone(),
            couleur: lettre.couleur,
            curseur: None,
            regard: None,
            vu: Instant::now(),
            lecture: Default::default(),
        });
        pair.lecture.lecteur = pair.lecture.lecteur.apprendre(&lettre.corps);
        pair.nom.clone_from(&lettre.nom);
        pair.couleur = lettre.couleur;
        pair.vu = Instant::now();
    }
}

#[cfg(test)]
mod tests;
