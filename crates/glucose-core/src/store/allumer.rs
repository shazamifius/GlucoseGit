//! **Allumer un mot** (ALLUME-1, fiche 714) : les nœuds qui le portent restent entiers et luisent, les
//! autres pâlissent ([`crate::lentille::PALI`]). Un regard, comme la caméra : ni le document, ni le
//! journal, ni un export n'en savent rien.

use super::{prochaine_version, Store};
use crate::lentille::Allumes;
use crate::types::Id;
use std::collections::HashSet;

impl Store {
    /// **Allume ces nœuds**, à la place de ceux d'avant ; rien : tout s'éteint.
    pub fn allumer(&mut self, noeuds: Option<HashSet<Id>>) {
        self.allumes = noeuds.map(|n| Allumes::nouveaux(prochaine_version(), n));
    }

    /// Ce qu'un mot allume, si un mot est allumé.
    pub fn allumes(&self) -> Option<&Allumes> {
        self.allumes.as_ref()
    }

    /// **Ce nœud luit-il ?** Il porte le mot allumé.
    pub fn est_allume(&self, id: &str) -> bool {
        self.allumes().is_some_and(|a| a.porte(id))
    }
}

#[cfg(test)]
mod tests;
