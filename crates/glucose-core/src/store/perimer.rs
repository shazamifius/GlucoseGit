//! **Ce qu'un geste d'ici a rendu faux s'en va avec lui** (RESERVE-1, fiches 671 § 5 et 677) : les champs qu'une autre version a
//! écrits dans un nœud, et que celle-ci ne sait pas tenir à jour.
//!
//! **Un seul endroit, la fin du geste**, comme les clés des photos qui sortent du disque : tout ce qui change le document y
//! passe. Le retrait fait partie du geste : `Ctrl+Z` rend le champ avec ce qu'il décrivait.

use super::journal::reserve::{perimes, Perime, Reserviste};
use super::journal::Slot;
use super::Store;
use crate::types::{Annotation, BoardImage};

impl Store {
    /// **Juste avant de fermer un geste.**
    pub(super) fn retirer_les_perimes(&mut self) {
        let Some((_, edits)) = self.journal.en_cours() else {
            return;
        };
        let photos = perimes::<BoardImage>(edits, &self.project);
        let notes = perimes::<Annotation>(edits, &self.project);
        self.poser_les_reserves::<BoardImage>(photos);
        self.poser_les_reserves::<Annotation>(notes);
    }

    fn poser_les_reserves<T: Reserviste>(&mut self, perimes: Vec<Perime>) {
        for (tableau, rang, reste) in perimes {
            let b = &mut self.project.boards[tableau];
            let id = b.id.clone();
            let noeud = &mut T::liste_mut(b)[rang];
            let avant = noeud.clone();
            *noeud.reserve_mut() = reste;
            let slot = Slot::changed(rang, avant, noeud.clone());
            self.journal.record(T::edition(id, slot));
        }
    }
}

#[cfg(test)]
#[path = "perimer_tests.rs"]
mod tests;
