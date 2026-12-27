//! **Qui est là** : un signe de vie venu en direct, et lui seul. Ce que la salle rejoue au rattrapage
//! porte la marque de séances finies, la sienne comprise : ses auteurs ne sont pas là (🐞 46).

use super::{CanevasPartage, Pair, BATTEMENT, CURSEUR, SILENCE};
use crate::app::GlucoseApp;
use glucose_core::salle::lettre::Lettre;
use glucose_core::store::journal::reste_ici::{reste, tableaux_d_ici};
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
        if lettre.marque == cp.qui.marque {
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
        pair.lecture.dit_son_appareil = !lettre.appareil.is_empty();
        pair.nom.clone_from(&lettre.nom);
        pair.couleur = lettre.couleur;
        pair.vu = Instant::now();
    }

    /// **Ce tableau est derrière un rideau personnel** : personne d'autre ne l'a, et rien n'en dit le nom (🐞 277).
    pub(super) fn derriere_un_rideau_personnel(&self, tableau: &str) -> bool {
        reste(tableau, &tableaux_d_ici(&self.store.project, None))
    }

    /// Sa souris dans le monde, si elle a bougé depuis le dernier curseur parti et qu'il est temps ;
    /// immobile, le même curseur repart toutes les `BATTEMENT` : être relié, c'est être là (🐞 47).
    /// Derrière un rideau personnel, elle est là, et nulle part : aucun tableau, toujours le même point.
    pub(super) fn curseur_a_partir(&self) -> Option<(String, f64, f64)> {
        let cp = self.lancement.agents.partage.as_ref()?;
        if cp.entree.attend() {
            return None;
        }
        let parti = cp.curseur_parti.as_ref();
        if parti.is_some_and(|(quand, ..)| quand.elapsed() < CURSEUR) {
            return None;
        }
        let dernier = || parti.map(|(_, t, x, y)| (t.clone(), *x, *y));
        let la = if self.curseur.vu {
            let souris = (self.mouse_pos.0, self.mouse_pos.1);
            let (x, y) = self.store.viewport().vers_le_monde(souris);
            (self.store.project.active_board_id.clone(), x, y)
        } else {
            dernier()?
        };
        let la = if self.derriere_un_rideau_personnel(&la.0) {
            (String::new(), 0.0, 0.0)
        } else {
            la
        };
        let immobile = dernier().is_some_and(|d| d == la);
        let bat = parti.is_some_and(|(quand, ..)| quand.elapsed() >= BATTEMENT);
        (!immobile || bat).then_some(la)
    }
}

#[cfg(test)]
mod tests;
