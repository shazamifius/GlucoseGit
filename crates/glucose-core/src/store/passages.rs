//! **Une membrane part ou revient : de combien a bougé ce qu'elle portait** (🐞 378).
//!
//! Qui supprime une minimisée en laisse les nœuds là où lui les voyait ([`super::etaler`]) : ils changent de place d'un bloc. Un
//! autre, entré dedans, les voyait ailleurs ; sa caméra doit faire ce pas-là, **et aucun autre**. Il se lit donc dans le geste
//! qui l'a fait, et non sur l'écran d'après : au retour d'une coupure, dix gestes s'appliquent dans la même image.

use super::journal::partage::{EditionPartagee, GestePartage};
use super::journal::{Edit, Slot};
use super::Store;
use crate::monde::pareils;
use crate::types::{Annotation, BoardImage};
use std::collections::BTreeMap;

/// Un pas du monde.
type Pas = (f64, f64);

/// **Un geste qui a retiré ou rendu des membranes** de ce tableau, chacune avec le pas de ce qu'elle portait.
#[derive(Debug, Clone, PartialEq)]
pub struct Passage {
    pub tableau: String,
    pub pas: Vec<(String, Pas)>,
}

impl Passage {
    /// Le pas de qui se tient dans la première de ces membranes que ce geste touche.
    pub fn pas_de(&self, chemin: &[String]) -> Option<Pas> {
        let de = |m: &String| self.pas.iter().find(|(id, _)| id == m);
        chemin.iter().find_map(de).map(|(_, pas)| *pas)
    }
}

impl Store {
    /// Les passages depuis la dernière lecture, dans l'ordre des gestes : ceux des autres, et `Ctrl+Z`, `Ctrl+Y`.
    pub fn prendre_les_passages(&mut self) -> Vec<Passage> {
        std::mem::take(&mut self.passages)
    }

    /// Le pas d'annulation qui vient de se faire a pu rendre une membrane, ou la reprendre.
    pub(super) fn noter_le_passage_du_pas(&mut self) {
        let Some(tx) = self.journal.dernier_publie() else {
            return;
        };
        if tx.edits.iter().any(|e| qui_passe(e).is_some()) {
            let geste = tx.a_partager(&self.project);
            self.passages.extend(passages(&geste));
        }
    }
}

/// La membrane que cette édition retire ou rend, et son tableau.
fn qui_passe(e: &Edit) -> Option<(&str, &str)> {
    let Edit::Annotation { board, slot } = e else {
        return None;
    };
    match (slot.before.as_deref(), slot.after.as_deref()) {
        (Some(m @ Annotation::Membrane { .. }), None)
        | (None, Some(m @ Annotation::Membrane { .. })) => Some((board, m.id())),
        _ => None,
    }
}

/// Ce qu'un geste dit d'un nœud : de combien il l'a déplacé, et les membranes qui l'ont porté, avant ou après.
#[derive(Default)]
struct Suivi<'a> {
    pas: Pas,
    portent: Vec<&'a str>,
}

/// Ce qu'on lit d'une note ou d'une photo : son nom, son coin, sa membrane.
type Lu<'a> = (&'a str, Pas, Option<&'a str>);

fn d_une_note(a: &Annotation) -> Option<Lu<'_>> {
    let r = a.rect()?;
    Some((a.id(), (r.left, r.top), a.membrane_id()))
}

fn d_une_photo(i: &BoardImage) -> Option<Lu<'_>> {
    let r = i.bounds();
    Some((&i.id, (r.left, r.top), i.membrane_id.as_deref()))
}

/// Un nœud qui était là avant et l'est encore : né ou parti dans ce geste, il n'a fait aucun pas.
fn suivre<'a, T>(
    suivis: &mut BTreeMap<&'a str, Suivi<'a>>,
    slot: &'a Slot<T>,
    lire: fn(&'a T) -> Option<Lu<'a>>,
) {
    let lu = |v: &'a Option<Box<T>>| v.as_deref().and_then(lire);
    let (Some((id, de, avant)), Some((_, vers, apres))) = (lu(&slot.before), lu(&slot.after))
    else {
        return;
    };
    let suivi = suivis.entry(id).or_default();
    suivi.pas = (suivi.pas.0 + vers.0 - de.0, suivi.pas.1 + vers.1 - de.1);
    suivi.portent.extend(avant.into_iter().chain(apres));
}

/// Le pas que le plus de nœuds ont fait : le même geste a pu en glisser un de plus.
fn le_plus_suivi(pas: &[Pas]) -> Option<Pas> {
    let pareil = |a: Pas, b: Pas| pareils(a.0, b.0) && pareils(a.1, b.1);
    let combien = |p: Pas| pas.iter().filter(|q| pareil(p, **q)).count();
    // Le premier l'emporte à égalité.
    (pas.iter().rev().copied()).max_by_key(|p| combien(*p))
}

/// **Ce que ce geste a retiré ou rendu de membranes**, et de combien il a déplacé ce que chacune portait. Un passage par tableau.
pub(super) fn passages(geste: &GestePartage) -> Vec<Passage> {
    let telles =
        |e: &'_ EditionPartagee| matches!(e, EditionPartagee::Telle(e) if qui_passe(e).is_some());
    if !geste.editions.iter().any(telles) {
        return Vec::new();
    }
    let mut par_tableau: BTreeMap<&str, (Vec<&str>, BTreeMap<&str, Suivi>)> = BTreeMap::new();
    for e in &geste.editions {
        match e {
            EditionPartagee::Telle(e) => {
                if let Some((tableau, m)) = qui_passe(e) {
                    par_tableau.entry(tableau).or_default().0.push(m);
                }
                match e {
                    Edit::Annotation { board, slot } => {
                        suivre(
                            &mut par_tableau.entry(board).or_default().1,
                            slot,
                            d_une_note,
                        );
                    }
                    Edit::Image { board, slot } => {
                        suivre(
                            &mut par_tableau.entry(board).or_default().1,
                            slot,
                            d_une_photo,
                        );
                    }
                    _ => {}
                }
            }
            EditionPartagee::Deplacement(d) => {
                let suivis = &mut par_tableau.entry(&d.board).or_default().1;
                for id in d.annotations.iter().chain(&d.images) {
                    let suivi = suivis.entry(id).or_default();
                    suivi.pas = (suivi.pas.0 + d.delta.0, suivi.pas.1 + d.delta.1);
                }
            }
        }
    }
    let passage = |(tableau, (passent, suivis)): (&str, (Vec<&str>, BTreeMap<&str, Suivi>))| {
        let pas_de = |m: &&str| {
            let portes = suivis.values().filter(|s| s.portent.contains(m));
            let pas: Vec<Pas> = portes.map(|s| s.pas).collect();
            Some((m.to_string(), le_plus_suivi(&pas)?))
        };
        let pas: Vec<(String, Pas)> = passent.iter().filter_map(pas_de).collect();
        (!pas.is_empty()).then(|| Passage {
            tableau: tableau.to_string(),
            pas,
        })
    };
    par_tableau.into_iter().filter_map(passage).collect()
}

#[cfg(test)]
#[path = "passages_tests.rs"]
mod tests;
