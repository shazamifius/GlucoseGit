//! **Un écart n'est pas un travail** (🐞 417, fiche 615) : au retour, ce qui diffère du passé commun sans qu'aucun geste d'ici y
//! ait touché vient d'un défaut. Le passé commun prend alors la valeur d'ici : la fusion n'y voit rien de changé, et la salle
//! l'emporte.
//!
//! Le danger est de l'autre côté, prendre un travail pour un écart : un geste compte pour tout ce qu'il nomme, un tableau posé
//! ou retiré pour tout ce qu'il porte.

use crate::store::journal::partage::{EditionPartagee, GestePartage, Nomme};
use crate::store::journal::{difference, Edit, Slot, Transaction};
use crate::store::noms_de_tableaux::est_d_ici;
use crate::types::{Board, Project};
use std::collections::{HashMap, HashSet};

/// Le nom du document n'est celui d'aucun élément.
const LE_DOCUMENT: &str = "";

/// **Ce que des gestes ont touché**, par son nom.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Touches(HashSet<String>);

impl Touches {
    /// Un geste de plus, nommé comme il part.
    pub fn apprendre(&mut self, geste: &GestePartage) {
        for e in &geste.editions {
            match e {
                EditionPartagee::Telle(e) => self.une_edition(e),
                EditionPartagee::Deplacement(d) => {
                    let bouts = d.bouts.iter().map(|b| &b.0);
                    let noms = (d.images.iter()).chain(&d.annotations).chain(&d.folders);
                    self.0.extend(noms.chain(bouts).cloned());
                }
            }
        }
    }

    /// Ce que ces éditions touchent. Un déplacement se dit par des rangs : il n'y est pas.
    pub fn par(geste: &Transaction) -> Self {
        let mut touches = Self::default();
        geste.edits.iter().for_each(|e| touches.une_edition(e));
        touches
    }

    /// **Ce que changer `avant` en `apres` touche.** Rien si l'un des deux est abîmé : la différence ne se dit pas.
    pub fn entre(avant: &Project, apres: &Project) -> Option<Self> {
        let mut touches = Self::default();
        touches.apprendre(&difference(avant, apres)?.a_partager(apres));
        Some(touches)
    }

    /// Il a touché celui-là.
    pub fn contient(&self, nom: &str) -> bool {
        self.0.contains(nom)
    }

    /// Ce que les deux ont touché.
    pub fn communs<'a>(&'a self, autres: &'a Self) -> impl Iterator<Item = &'a String> {
        self.0.intersection(&autres.0)
    }

    /// Ceux-là aussi.
    pub fn joindre(&mut self, autres: Touches) {
        self.0.extend(autres.0);
    }

    fn une_edition(&mut self, e: &Edit) {
        match e {
            Edit::Image { slot, .. } => self.une_case(slot),
            Edit::Annotation { slot, .. } => self.une_case(slot),
            Edit::Folder { slot, .. } => self.une_case(slot),
            Edit::Panel { slot, .. } => self.une_case(slot),
            Edit::Storyboard { slot, .. } => self.une_case(slot),
            Edit::Domain { slot } => self.une_case(slot),
            Edit::Preset { slot } => self.une_case(slot),
            Edit::Board { slot } => {
                for b in slot.before.iter().chain(&slot.after) {
                    self.0.extend(noms_du_tableau(b).map(str::to_string));
                }
            }
            Edit::Zones { board, .. } | Edit::BoardName { board, .. } => {
                self.0.insert(board.clone());
            }
            Edit::ProjectName { .. } => {
                self.0.insert(LE_DOCUMENT.into());
            }
            // Un déplacement part nommé ; l'onglet regardé et l'ordre des onglets ne changent aucun élément.
            Edit::Translation { .. } | Edit::ActiveBoard { .. } | Edit::BoardOrder { .. } => {}
        }
    }

    fn une_case<T: Nomme>(&mut self, slot: &Slot<T>) {
        let noms = slot.before.iter().chain(&slot.after);
        self.0.extend(noms.map(|x| x.nom().to_string()));
    }

    fn a(&self, nom: &str) -> bool {
        self.0.contains(nom)
    }
}

/// Le tableau, et tout ce qu'il porte.
fn noms_du_tableau(b: &Board) -> impl Iterator<Item = &str> {
    fn noms<T: Nomme>(liste: &[T]) -> impl Iterator<Item = &str> {
        liste.iter().map(Nomme::nom)
    }
    std::iter::once(b.id.as_str())
        .chain(noms(&b.images))
        .chain(noms(&b.annotations))
        .chain(noms(&b.folders))
        .chain(noms(&b.panels))
        .chain(noms(&b.storyboards))
}

/// **Le passé commun prend la valeur d'ici partout où aucun geste d'ici n'a touché.** Rend le nom de chaque élément ainsi rendu
/// à la salle ; vide, `ancetre` n'a pas bougé.
pub(super) fn oublier_les_ecarts(
    ancetre: &mut Project,
    ici: &Project,
    touches: &Touches,
) -> Vec<String> {
    let mut ecarts = Vec::new();
    if !touches.a(LE_DOCUMENT) {
        ancetre.name.clone_from(&ici.name);
    }
    let libre = |nom: &str| !touches.a(nom);
    une_liste(&mut ancetre.domains, &ici.domains, libre, &mut ecarts);
    une_liste(&mut ancetre.presets, &ici.presets, libre, &mut ecarts);
    for a in &mut ancetre.boards {
        let Some(l) = ici.boards.iter().find(|b| b.id == a.id) else {
            continue;
        };
        if libre(&a.id) {
            a.name.clone_from(&l.name);
            a.zones.clone_from(&l.zones);
        }
        une_liste(&mut a.images, &l.images, libre, &mut ecarts);
        une_liste(&mut a.annotations, &l.annotations, libre, &mut ecarts);
        une_liste(&mut a.folders, &l.folders, libre, &mut ecarts);
        une_liste(&mut a.panels, &l.panels, libre, &mut ecarts);
        une_liste(&mut a.storyboards, &l.storyboards, libre, &mut ecarts);
    }
    // Un tableau des deux côtés vient de se comparer dedans : ici, seulement ceux d'un seul côté.
    // Jamais un rideau personnel : la salle ne l'a pas, elle ne saurait pas le rendre.
    let des_deux: HashSet<String> = (ancetre.boards.iter())
        .filter(|a| ici.boards.iter().any(|b| b.id == a.id))
        .map(|a| a.id.clone())
        .collect();
    let intouches: HashSet<String> = (ancetre.boards.iter().chain(&ici.boards))
        .filter(|b| !des_deux.contains(&b.id) && !est_d_ici(&b.id))
        .filter(|b| noms_du_tableau(b).all(libre))
        .map(|b| b.id.clone())
        .collect();
    let seuls = |nom: &str| intouches.contains(nom);
    une_liste(&mut ancetre.boards, &ici.boards, seuls, &mut ecarts);
    ecarts
}

/// Une liste : chaque élément `libre` y devient celui d'ici, ou en part s'il n'y est pas. Une taille remesurée à l'ouverture suit
/// la même règle, sans se compter.
fn une_liste<T: Nomme + Clone + PartialEq>(
    ancetre: &mut Vec<T>,
    ici: &[T],
    libre: impl Fn(&str) -> bool,
    ecarts: &mut Vec<String>,
) {
    if ancetre.as_slice() == ici {
        return;
    }
    let d_ici: HashMap<&str, &T> = ici.iter().map(|x| (x.nom(), x)).collect();
    ancetre.retain_mut(|a| {
        if !libre(a.nom()) {
            return true;
        }
        let l = d_ici.get(a.nom());
        if l.is_none_or(|l| l.differe_a_voir(a)) {
            ecarts.push(a.nom().to_string());
        }
        if let Some(l) = l {
            a.clone_from(l);
        }
        l.is_some()
    });
    let connus: HashSet<String> = ancetre.iter().map(|a| a.nom().to_string()).collect();
    for (rang, l) in ici.iter().enumerate() {
        if connus.contains(l.nom()) || !libre(l.nom()) {
            continue;
        }
        // Après son voisin d'ici : l'ordre n'est pas un changement.
        let avant = ici[..rang].last().map(Nomme::nom);
        let place = avant.and_then(|v| ancetre.iter().position(|a| a.nom() == v));
        ancetre.insert(place.map_or(0, |p| p + 1), l.clone());
        ecarts.push(l.nom().to_string());
    }
}

#[cfg(test)]
#[path = "ecarts_tests.rs"]
mod tests;
