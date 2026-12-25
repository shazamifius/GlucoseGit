//! **Ce qu'une IA a posé** (fiche 560) : de quoi le montrer à l'utilisateur, qui décide. Un nœud où quelqu'un
//! d'autre a écrit depuis n'est plus seulement à elle : il se compte, il ne se choisit pas.

use crate::persist::histoire::Auteur;
use crate::store::Store;
use crate::types::Id;

/// Les nœuds qu'une IA a posés, et qui y sont encore.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Poses {
    /// Sur ce tableau, et de sa seule main : dans sa membrane, ou là où on les a déplacés.
    pub ici: Vec<Id>,
    /// Les mêmes, sur un autre tableau.
    pub ailleurs: usize,
    /// Ceux où quelqu'un d'autre a écrit aussi, où qu'ils soient.
    pub partages: usize,
}

impl Store {
    /// **Ce que l'IA qui signe ainsi a posé**, vu de ce tableau.
    pub fn poses_par(&self, signature: &str, tableau: &str) -> Poses {
        let mut poses = Poses::default();
        let Some(elle) = Auteur::d_un_agent(signature).en_mots() else {
            return poses;
        };
        for b in &self.project.boards {
            let Some(ecrits) = self.journal.provenances.get(&b.id) else {
                continue;
            };
            let noeuds = b.annotations.iter().map(|a| a.id());
            for id in noeuds.chain(b.images.iter().map(|i| i.id.as_str())) {
                let Some(p) = ecrits.get(id).filter(|p| p.par.first() == Some(&elle)) else {
                    continue;
                };
                match (p.par.len(), b.id == tableau) {
                    (1, true) => poses.ici.push(id.to_string()),
                    (1, false) => poses.ailleurs += 1,
                    _ => poses.partages += 1,
                }
            }
        }
        poses
    }
}
