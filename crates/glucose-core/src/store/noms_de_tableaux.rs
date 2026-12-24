//! **Un nom de tableau dit où il est** : d'ici, dans tel rideau ouvert, ou à tous.
//!
//! ```text
//! ici-<racine>                  un rideau personnel, jamais ouvert
//! ici-<racine>~<numéro>         le même, repris
//! rideau-<racine>~<numéro>      le même, ouvert aux autres
//! <rideau>/<numéro>             ce qu'on ouvre depuis lui, à tous les étages
//! board-<numéro>                à tous
//! ```
//!
//! **Un nom d'ici ne part jamais**, et rien n'est à déduire pour le savoir. Ouvrir ou reprendre un rideau change son nom : un nom
//! ne vit qu'une fois, dans un seul sens. La racine, elle, reste : elle retrouve le rideau vivant.
//!
//! La garde n'est pas aux endroits où un tableau naît, mais **à la fin de chaque geste** ([`Store::nommer_selon_le_lieu`]) :
//! un document ajouté, un état restauré, un fichier d'avant cette règle portent des noms qui ne disent rien.

use super::journal::reste_ici::rideaux_personnels;
use super::journal::{Edit, Slot, Whole};
use super::Store;
use crate::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};

const ICI: &str = "ici-";
const OUVERT: &str = "rideau-";

/// **Ce nom est d'ici** : il ne part jamais, et rien de ce qui arrive ne le touche.
pub fn est_d_ici(nom: &str) -> bool {
    nom.starts_with(ICI)
}

/// Le rideau que dit ce nom : le sien, ou celui d'où l'on ouvre ce tableau. Aucun s'il est à tous.
pub(super) fn rideau_dit(nom: &str) -> Option<&str> {
    (nom.starts_with(ICI) || nom.starts_with(OUVERT))
        .then(|| nom.split_once('/').map_or(nom, |(rideau, _)| rideau))
}

/// Ce que ce rideau garde d'une ouverture à l'autre.
fn racine(nom: &str) -> Option<&str> {
    let nom = rideau_dit(nom)?;
    let nom = nom.strip_prefix(ICI).or(nom.strip_prefix(OUVERT))?;
    Some(nom.split_once('~').map_or(nom, |(racine, _)| racine))
}

impl Store {
    /// Le nom d'un tableau ouvert depuis celui-ci : il dit le rideau où il naît.
    pub(super) fn nommer_depuis(&mut self, parent: &str) -> String {
        match rideau_dit(parent) {
            Some(rideau) => {
                let rideau = rideau.to_string();
                self.nommer_dans(&rideau)
            }
            None => self.generate_id("board"),
        }
    }

    /// `<rideau>/<numéro>`.
    fn nommer_dans(&mut self, rideau: &str) -> String {
        let numero = self.generate_id("");
        format!("{rideau}/{}", numero.trim_start_matches('-'))
    }

    /// Le nom d'ici d'un rideau : le premier, ou celui qui suit `ancien`.
    pub(super) fn nommer_d_ici(&mut self, ancien: Option<&str>) -> String {
        let numero = self.generate_id("");
        let numero = numero.trim_start_matches('-');
        match ancien.and_then(racine) {
            Some(racine) => format!("{ICI}{racine}~{numero}"),
            None => format!("{ICI}{numero}"),
        }
    }

    /// **Tout ce qu'on atteint depuis un de mes rideaux personnels porte un nom d'ici, et le sien** : sinon, son nom change, et
    /// rend de quoi le défaire. À la fin d'un geste, et à l'entrée dans une salle.
    pub(super) fn nommer_selon_le_lieu(&mut self) -> Vec<Edit> {
        let moi = self.proprietaire.clone();
        let notes = self.project.boards.iter().flat_map(|b| &b.annotations);
        let rideaux: Vec<String> = (rideaux_personnels(notes, moi.as_deref()))
            .filter_map(|c| c.board_id.clone())
            .collect();
        let mut neufs = HashMap::new();
        for ancien in rideaux {
            if neufs.contains_key(&ancien) || !self.a_ce_tableau(&ancien) {
                continue;
            }
            let rideau = if rideau_dit(&ancien) == Some(&*ancien) && est_d_ici(&ancien) {
                ancien.clone()
            } else {
                let neuf = self.nommer_d_ici(Some(&ancien));
                neufs.insert(ancien.clone(), neuf.clone());
                neuf
            };
            for dedans in self.ouverts_par_des_dossiers(&ancien) {
                if rideau_dit(&dedans) != Some(&*rideau) {
                    let neuf = self.nommer_dans(&rideau);
                    neufs.entry(dedans).or_insert(neuf);
                }
            }
        }
        self.changer_les_noms(&neufs, &HashMap::new())
    }

    fn a_ce_tableau(&self, id: &str) -> bool {
        self.project.boards.iter().any(|b| b.id == id)
    }

    /// Les tableaux qu'on atteint par des dossiers depuis celui-ci, lui excepté, dans un ordre qui ne change pas.
    fn ouverts_par_des_dossiers(&self, depuis: &str) -> Vec<String> {
        let mut vus = vec![depuis.to_string()];
        let mut i = 0;
        while i < vus.len() {
            let tableau = self.project.boards.iter().find(|b| b.id == vus[i]);
            for d in tableau.into_iter().flat_map(|b| &b.folders) {
                if !vus.contains(&d.child_board_id) && self.a_ce_tableau(&d.child_board_id) {
                    vus.push(d.child_board_id.clone());
                }
            }
            i += 1;
        }
        vus.remove(0);
        vus
    }

    /// **Ces tableaux prennent un nom neuf**, et tout ce qui les nomme avec eux : dossiers, portails, fiches des rideaux, tableau
    /// regardé. `fiches` : les rideaux dont l'identifiant change aussi. Rend ce qui le dit ; chaque ancien tableau est retiré.
    pub(super) fn changer_les_noms(
        &mut self,
        tableaux: &HashMap<String, String>,
        fiches: &HashMap<String, String>,
    ) -> Vec<Edit> {
        if tableaux.is_empty() && fiches.is_empty() {
            return Vec::new();
        }
        let mut edits = Vec::new();
        let anciens: HashSet<&String> = tableaux.keys().collect();
        let poses: Vec<Board> = (self.project.boards.iter())
            .filter(|b| anciens.contains(&b.id))
            .cloned()
            .map(|mut b| {
                b.id.clone_from(&tableaux[&b.id]);
                renommer_dedans(&mut b, tableaux, fiches);
                b
            })
            .collect();
        for b in poses {
            let at = self.project.boards.len();
            edits.push(Edit::Board {
                slot: Slot::inserted(at, b.clone()),
            });
            self.project.boards.push(b);
        }
        for b in &mut self.project.boards {
            if !anciens.contains(&b.id) {
                edits.extend(renommer_dans_les_autres(b, tableaux, fiches));
            }
        }
        while let Some(i) = (self.project.boards.iter()).position(|b| anciens.contains(&b.id)) {
            let b = self.project.boards.remove(i);
            edits.push(Edit::Board {
                slot: Slot::removed(i, b),
            });
        }
        if let Some(n) = tableaux.get(&self.project.active_board_id).cloned() {
            let avant = std::mem::replace(&mut self.project.active_board_id, n.clone());
            edits.push(Edit::ActiveBoard {
                whole: Whole::new(avant, n),
            });
        }
        edits
    }
}

/// Un tableau entier : ses dossiers, ses portails, ses fiches.
fn renommer_dedans(
    b: &mut Board,
    tableaux: &HashMap<String, String>,
    fiches: &HashMap<String, String>,
) {
    for d in &mut b.folders {
        changer(&mut d.child_board_id, tableaux);
    }
    for a in &mut b.annotations {
        renommer_la_note(a, tableaux, fiches);
    }
}

/// Un tableau qui garde son nom : ce qui y change, une édition par nœud.
fn renommer_dans_les_autres(
    b: &mut Board,
    tableaux: &HashMap<String, String>,
    fiches: &HashMap<String, String>,
) -> Vec<Edit> {
    let mut edits = Vec::new();
    for (i, d) in b.folders.iter_mut().enumerate() {
        let avant = d.clone();
        if changer(&mut d.child_board_id, tableaux) {
            edits.push(Edit::Folder {
                board: b.id.clone(),
                slot: Slot::changed(i, avant, d.clone()),
            });
        }
    }
    for (i, a) in b.annotations.iter_mut().enumerate() {
        let avant = a.clone();
        if renommer_la_note(a, tableaux, fiches) {
            edits.push(Edit::Annotation {
                board: b.id.clone(),
                slot: Slot::changed(i, avant, a.clone()),
            });
        }
    }
    edits
}

fn renommer_la_note(
    a: &mut Annotation,
    tableaux: &HashMap<String, String>,
    fiches: &HashMap<String, String>,
) -> bool {
    match a {
        Annotation::Arrow {
            target_board_id: Some(t),
            ..
        } => changer(t, tableaux),
        Annotation::Membrane { curtains, .. } => {
            let mut change = false;
            for c in curtains {
                change |= changer(&mut c.id, fiches);
                if let Some(t) = &mut c.board_id {
                    change |= changer(t, tableaux);
                }
            }
            change
        }
        _ => false,
    }
}

fn changer(nom: &mut String, neufs: &HashMap<String, String>) -> bool {
    let Some(neuf) = neufs.get(nom) else {
        return false;
    };
    nom.clone_from(neuf);
    true
}

#[cfg(test)]
#[path = "noms_de_tableaux_tests.rs"]
mod tests;
