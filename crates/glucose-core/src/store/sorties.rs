//! **Une photo qui sort de son dossier du disque prend une clé à elle** (🐞 242) : copiée, glissée,
//! coupée, dupliquée, ou une vidéo gardée à côté qui entre au document.
//!
//! Dans le miroir, sa clé est le chemin de son fichier, et montre toujours le disque. Dehors, elle est
//! du document : sous la même clé, ses octets scellés cachaient au dossier la photo d'aujourd'hui, et
//! le nom de ses dossiers partait chez les autres.
//!
//! **Un seul endroit, la fin du geste** : tout ce qui change le document y passe, quel que soit le
//! chemin par lequel la photo est sortie. La clé neuve fait partie du geste : `Ctrl+Z` la rend au disque.

use super::journal::{images_changees, Edit, Slot};
use super::Store;
use crate::miroir_disque::{reste_dehors, tableaux_du_disque};
use crate::types::Id;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

type Donner = dyn Fn(&str) -> Option<String> + Send + Sync;

/// **Qui donne sa clé à un fichier resté sur le disque** : l'application, qui connaît le disque. Rien
/// pour une clé qui n'en est pas un. Sans elle, une photo garde la sienne.
#[derive(Clone, Default)]
pub struct Cles(Option<Arc<Donner>>);

impl Cles {
    pub fn donnees_par(f: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Self {
        Self(Some(Arc::new(f)))
    }
}

impl std::fmt::Debug for Cles {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Cles")
    }
}

impl Store {
    /// **Juste avant de fermer un geste** : ce qu'il a fait sortir du disque prend sa clé, dans ce geste.
    pub(super) fn donner_leur_cle_aux_sorties(&mut self) {
        let Some(donner) = self.cles.0.clone() else {
            return;
        };
        for (tableau, ids) in self.sorties_du_geste() {
            let Some(b) = self.project.boards.iter_mut().find(|b| b.id == tableau) else {
                continue;
            };
            let mut edits = Vec::new();
            for (rang, img) in b.images.iter_mut().enumerate() {
                let Some(cle) = (ids.contains(&img.id))
                    .then(|| donner(img.src.as_deref()?))
                    .flatten()
                else {
                    continue;
                };
                let avant = img.clone();
                (img.src, img.asset) = (Some(cle), None);
                edits.push(Edit::Image {
                    board: tableau.clone(),
                    slot: Slot::changed(rang, avant, img.clone()),
                });
            }
            for e in edits {
                self.journal.record(e);
            }
        }
    }

    /// Les photos que le geste ouvert a fait sortir, par tableau. Déplacée, une photo déjà dehors n'est
    /// pas sortie : un autre participant a pu l'y mettre, et son fichier n'entre que de la main d'ici.
    fn sorties_du_geste(&self) -> HashMap<Id, HashSet<Id>> {
        let mut sorties: HashMap<Id, HashSet<Id>> = HashMap::new();
        let changees = images_changees(self.journal.en_cours().map_or(&[], |(_, e)| e));
        if changees.is_empty() {
            return sorties;
        }
        let disque = tableaux_du_disque(&self.project);
        for (tableau, avant, img) in changees {
            if !reste_dehors(&disque, tableau, img)
                && avant.is_none_or(|a| reste_dehors(&disque, tableau, a))
            {
                let ids = sorties.entry(tableau.to_string()).or_default();
                ids.insert(img.id.clone());
            }
        }
        sorties
    }
}

#[cfg(test)]
mod tests;
