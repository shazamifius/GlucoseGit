//! **La place qu'un document peut prendre en mémoire** (🐞 540) : quelques mégaoctets d'un fichier venu d'ailleurs en font des
//! gigaoctets une fois ouverts, et un téléphone ferme alors Glucose sans un mot.

use super::disque::Disque;
use crate::memoire::Memoire;
use std::path::Path;

impl Disque {
    /// **Ce que `chemin` peut occuper**, lu maintenant. Un document déjà ouvert ici, ou né ici, n'a pas de borne : ce qu'on a
    /// fait ne se refuse jamais.
    pub(crate) fn place_pour(&self, chemin: &Path) -> usize {
        let d_ici = chemin.starts_with(&self.brouillons)
            || (self.brouillons.parent())
                .is_some_and(|glucose| crate::recensement::deja_ouvert(glucose, chemin));
        match d_ici {
            true => usize::MAX,
            false => Memoire::place_d_un_document((self.machine)()),
        }
    }
}

#[cfg(test)]
mod tests;
