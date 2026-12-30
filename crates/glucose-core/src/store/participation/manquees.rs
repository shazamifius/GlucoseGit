//! **Ce qu'un pas de ma pile n'a pas pu faire** (🐞 464) : sur un canevas partagé, une note que j'ai alignée peut avoir été
//! retirée par un autre. `Ctrl+Z` défait le reste du geste ; sa part à elle sortait des piles sans un mot, et la note,
//! revenue, restait alignée pour toujours.

use super::portes::porte_touchee;
use crate::store::journal::partage::{Deplacement, EditionPartagee, GestePartage};
use crate::store::journal::Edit;
use crate::types::{Annotation, Board, Project};
use std::collections::{HashMap, HashSet};

/// Ce qu'un tableau porte, par sorte et par nom.
#[derive(Default)]
struct Presents<'a> {
    images: HashSet<&'a str>,
    annotations: HashSet<&'a str>,
    dossiers: HashSet<&'a str>,
}

impl<'a> Presents<'a> {
    fn de(t: &'a Board) -> Self {
        Self {
            images: t.images.iter().map(|i| i.id.as_str()).collect(),
            annotations: t.annotations.iter().map(Annotation::id).collect(),
            dossiers: t.folders.iter().map(|f| f.id.as_str()).collect(),
        }
    }
}

/// **Les éditions de ce geste dont la cible n'est pas là** — d'un déplacement, sa seule part absente. Une pose n'a pas de
/// cible ; les portes des rideaux ont leur propre loi ([`super::portes::avec_ses_portes`]) ; le retrait d'un dossier va avec
/// celui de son tableau, et ne se retente pas seul.
pub(super) fn manquees(geste: &GestePartage, projet: &Project) -> GestePartage {
    let mut vus: HashMap<&str, Presents> = HashMap::new();
    let mut editions = Vec::new();
    for e in &geste.editions {
        let Some(board) = tableau_de(e) else {
            continue;
        };
        let la = vus.entry(board).or_insert_with(|| {
            let t = projet.boards.iter().find(|t| t.id == board);
            t.map_or_else(Presents::default, Presents::de)
        });
        editions.extend(la.part_absente(e));
    }
    GestePartage { editions }
}

/// Le tableau du nœud que cette édition change, retire ou déplace.
fn tableau_de(e: &EditionPartagee) -> Option<&str> {
    match e {
        EditionPartagee::Deplacement(d) => Some(&d.board),
        EditionPartagee::Telle(Edit::Image { board, slot }) => slot.before.as_ref().map(|_| board),
        EditionPartagee::Telle(Edit::Annotation { board, slot }) => {
            slot.before.as_ref().map(|_| board)
        }
        EditionPartagee::Telle(Edit::Folder { board, slot }) => {
            (slot.before.as_ref().and(slot.after.as_ref())).map(|_| board)
        }
        EditionPartagee::Telle(_) => None,
    }
    .map(String::as_str)
}

impl Presents<'_> {
    fn part_absente(&self, e: &EditionPartagee) -> Option<EditionPartagee> {
        let manque = match e {
            EditionPartagee::Deplacement(d) => {
                return self.deplacement_absent(d).map(EditionPartagee::Deplacement);
            }
            EditionPartagee::Telle(Edit::Image { slot, .. }) => {
                (slot.before.as_ref()).is_some_and(|i| !self.images.contains(i.id.as_str()))
            }
            EditionPartagee::Telle(Edit::Annotation { slot, .. }) => {
                let absente = |a: &Annotation| !self.annotations.contains(a.id());
                slot.before.as_deref().is_some_and(absente) && porte_touchee(e).is_none()
            }
            EditionPartagee::Telle(Edit::Folder { slot, .. }) => {
                (slot.before.as_ref()).is_some_and(|f| !self.dossiers.contains(f.id.as_str()))
            }
            EditionPartagee::Telle(_) => false,
        };
        manque.then(|| e.clone())
    }

    fn deplacement_absent(&self, d: &Deplacement) -> Option<Deplacement> {
        let hors = |noms: &[String], la: &HashSet<&str>| -> Vec<String> {
            let absents = noms.iter().filter(|n| !la.contains(n.as_str()));
            absents.cloned().collect()
        };
        let bouts = d.bouts.iter();
        let part = Deplacement {
            board: d.board.clone(),
            delta: d.delta,
            images: hors(&d.images, &self.images),
            annotations: hors(&d.annotations, &self.annotations),
            bouts: bouts
                .filter(|(n, _)| !self.annotations.contains(n.as_str()))
                .cloned()
                .collect(),
            folders: hors(&d.folders, &self.dossiers),
        };
        let rien = part.images.is_empty()
            && part.annotations.is_empty()
            && part.bouts.is_empty()
            && part.folders.is_empty();
        (!rien).then_some(part)
    }
}

#[cfg(test)]
#[path = "manquees_tests.rs"]
mod tests;
