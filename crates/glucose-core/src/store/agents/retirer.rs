//! **Une IA retire ce qu'elle nomme**, comme la touche Suppr : un nœud, une flèche, un dossier.

use super::Refus;
use crate::store::Store;
use std::collections::HashMap;

/// Ce qu'un retrait a fait.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Retrait {
    /// Combien des nœuds nommés sont partis.
    pub retires: usize,
    /// Combien de nœuds sont partis avec les dossiers, tout ce qu'ils contenaient compris : une IA ne
    /// vide pas un dossier plein sans le savoir.
    pub avec_les_dossiers: usize,
    /// Les noms que ce tableau ne porte pas : rien n'est parti pour eux.
    pub introuvables: Vec<String>,
}

impl Store {
    /// **Retire des nœuds**, et avec eux les flèches qui n'ont plus de bout. Un dossier part avec ce
    /// qu'il contient (🐞 226) : le geste de la touche Suppr, qu'un `Ctrl+Z` rend entier. Un nom
    /// absent de ce tableau est dit : « 0 » seul n'apprenait rien.
    pub fn retirer_pour_un_agent(
        &mut self,
        board_id: &str,
        ids: &[&str],
    ) -> Result<Retrait, Refus> {
        self.tableau_existe(board_id)?;
        let mut fait = Retrait::default();
        let (mut noeuds, mut dossiers) = (Vec::new(), Vec::new());
        for (rang, id) in ids.iter().enumerate() {
            if ids[..rang].contains(id) {
                continue;
            }
            let est_un_dossier = (self.project.boards.iter())
                .any(|b| b.id == board_id && b.folders.iter().any(|f| f.id == *id));
            if est_un_dossier {
                dossiers.push(*id);
            } else if self.image(board_id, id).is_some()
                || self.project.annotation(board_id, id).is_some()
            {
                noeuds.push(*id);
            } else {
                fait.introuvables.push(id.to_string());
            }
        }
        fait.retires = noeuds.len() + dossiers.len();
        self.remove_images(board_id, &noeuds);
        self.remove_annotations(board_id, &noeuds);
        if !dossiers.is_empty() {
            let avant = self.noeuds_par_tableau();
            self.remove_folders(board_id, &dossiers);
            let restent = self.noeuds_par_tableau();
            fait.avec_les_dossiers = (avant.iter())
                .filter(|(tableau, _)| !restent.contains_key(*tableau))
                .map(|(_, noeuds)| noeuds)
                .sum();
        }
        Ok(fait)
    }

    /// Combien de nœuds porte chaque tableau, flèches comprises.
    fn noeuds_par_tableau(&self) -> HashMap<String, usize> {
        (self.project.boards.iter())
            .map(|b| {
                let noeuds = b.images.len() + b.annotations.len() + b.folders.len();
                (b.id.clone(), noeuds)
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "retirer_tests.rs"]
mod tests;
