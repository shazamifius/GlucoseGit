//! **Ce qu'un texte a sous lui** (fiche 676). « Texte nu » retire le papier d'un texte posé sur le canevas ; posé sur une photo, un
//! dossier, un post-it ou un autre texte, il le garde : ses lettres ne s'y liraient pas.
//!
//! **Ni un texte voisin que la fenêtre allumée éclaire vivement** (fiche 726) : la lumière passerait derrière ses lettres.
//!
//! **Une membrane ne compte pas** : son voile laisse lire, et presque tous ses textes y vivent.
//!
//! Relevé avec l'index, quand le document change, et seulement si « Texte nu » est allumé : pendant qu'on glisse un texte, son papier
//! ne va et vient pas ; il se décide quand on le pose.

use crate::renderer::Renderer;
use glucose_core::geometry::Rect;
use glucose_core::quadtree::{SpatialHash, Visibles};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Board};
use std::collections::HashSet;

/// Les textes posés sur quelque chose, tels que l'index les a vus.
#[derive(Debug, Default)]
pub struct Poses {
    textes: HashSet<String>,
    a_jour: bool,
    revision: u64,
    /// La fenêtre allumée se montre-t-elle ? Celui qu'elle entoure, et ceux qu'elle éclaire.
    fenetre: bool,
    allume: Option<String>,
    eclaires: HashSet<String>,
}

impl Poses {
    pub fn contient(&self, id: &str) -> bool {
        self.textes.contains(id) || self.eclaires.contains(id)
    }

    /// L'essai « Fenêtre allumée », à dire avant de relever.
    pub(in crate::renderer) fn montrer_la_fenetre(&mut self, allumee: bool) {
        self.fenetre = allumee;
    }

    /// Change quand la liste change, et seulement alors.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// L'index s'est rangé de nouveau : à relire.
    pub(super) fn perimer(&mut self) {
        self.a_jour = false;
    }

    fn eclairer(&mut self, allume: Option<String>, eclaires: HashSet<String>) {
        self.allume = allume;
        if self.eclaires != eclaires {
            self.eclaires = eclaires;
            self.revision += 1;
        }
    }

    fn remplacer(&mut self, textes: HashSet<String>) {
        self.a_jour = true;
        if self.textes != textes {
            self.textes = textes;
            self.revision += 1;
        }
    }
}

impl Renderer {
    /// Relit les textes posés sur quelque chose, si l'index a changé et si « Texte nu » le demande.
    pub(in crate::renderer) fn tenir_les_poses(&mut self, store: &Store, board: &Board) {
        if !self.theme.texte_nu {
            return;
        }
        let poses = &mut self.defilement.poses;
        let lumiere = (poses.fenetre)
            .then(|| crate::renderer::essais::eclaire(store, board))
            .flatten();
        let allume = lumiere.as_ref().map(|(id, _)| id);
        // Le même bloc allumé, sur le même index : rien n'a pu changer. Glissé, il se relit quand on le pose.
        if !poses.a_jour || poses.allume.as_ref() != allume {
            let eclaires = lumiere
                .as_ref()
                .map(|l| textes_eclaires(board, &self.spatial_hash, l));
            poses.eclairer(allume.cloned(), eclaires.unwrap_or_default());
        }
        if !poses.a_jour {
            poses.remplacer(textes_poses(board, &self.spatial_hash));
        }
    }
}

/// Les textes que cette lumière touche, sans celui qui la porte : sa carte la découpe.
fn textes_eclaires(
    board: &Board,
    index: &SpatialHash,
    (allume, region): &(String, Rect),
) -> HashSet<String> {
    let mut voisins = Vec::new();
    let (droite, bas) = (region.right(), region.bottom());
    index.query_rect_ranks_into(region.left, region.top, droite, bas, 0.0, &mut voisins);
    (Visibles::nouvelles(&voisins, board).annotations())
        .filter(|a| matches!(a, Annotation::Text { .. }) && a.id() != allume)
        .filter(|a| a.rect().is_some_and(|b| b.overlaps(*region)))
        .map(|a| a.id().to_string())
        .collect()
}

/// Une question à l'index par texte : seuls ses voisins se regardent.
fn textes_poses(board: &Board, index: &SpatialHash) -> HashSet<String> {
    let mut voisins = Vec::new();
    let mut poses = HashSet::new();
    for (rang, ann) in board.annotations_avec_rang() {
        let Some(boite) = ann
            .rect()
            .filter(|_| matches!(ann, Annotation::Text { .. }))
        else {
            continue;
        };
        let (droite, bas) = (boite.right(), boite.bottom());
        index.query_rect_ranks_into(boite.left, boite.top, droite, bas, 0.0, &mut voisins);
        if a_dessous(Visibles::nouvelles(&voisins, board), (rang as u32, boite)) {
            poses.insert(ann.id().to_string());
        }
    }
    poses
}

/// Quelque chose de ces voisins passe-t-il sous le texte de ce rang ? Les photos et les dossiers passent sous tous les textes ; un
/// post-it ou un texte, sous ceux qui le suivent dans le tableau.
fn a_dessous(voisins: Visibles<'_>, (rang, boite): (u32, Rect)) -> bool {
    let avant = |a: &Annotation| {
        matches!(a, Annotation::Text { .. } | Annotation::Sticky { .. })
            && a.rect().is_some_and(|b| b.overlaps(boite))
    };
    voisins.images().any(|i| i.bounds().overlaps(boite))
        || voisins.dossiers().any(|d| d.rect().overlaps(boite))
        || (voisins.annotations_indexees())
            .take_while(|(i, _)| *i < rang)
            .any(|(_, a)| avant(a))
}

#[cfg(test)]
#[path = "poses_tests.rs"]
mod tests;
