//! **Changer de nom n'est pas un geste à défaire** : le nom est un réglage, gardé hors du document, et
//! `Ctrl+Z` ne le rend pas. Ses rideaux en portent une copie ; un `Ctrl+Z` qui rendait l'ancienne les
//! laissait à quelqu'un qui n'existe plus, et le changement suivant ne les retrouvait pas.
//!
//! Le changement s'écrit donc dans l'histoire sans entrer dans la pile, et **ce que la pile garde prend
//! le nom neuf** : défaire ou refaire n'importe quel geste rend un rideau qui porte celui d'aujourd'hui.

use super::partage::{EditionPartagee, GestePartage};
use super::{Edit, Journal, Transaction};
use crate::types::{Annotation, MembraneCurtain};

/// Ce qui remet le nom neuf sur un rideau, s'il portait l'ancien.
pub(crate) type Signer<'a> = &'a dyn Fn(&mut MembraneCurtain);

fn dans_l_annotation(a: &mut Annotation, signer: Signer<'_>) {
    if let Annotation::Membrane { curtains, .. } = a {
        curtains.iter_mut().for_each(signer);
    }
}

fn dans_l_edition(edit: &mut Edit, signer: Signer<'_>) {
    match edit {
        Edit::Annotation { slot, .. } => [&mut slot.before, &mut slot.after]
            .into_iter()
            .flatten()
            .for_each(|a| dans_l_annotation(a, signer)),
        Edit::Board { slot } => [&mut slot.before, &mut slot.after]
            .into_iter()
            .flatten()
            .flat_map(|b| b.annotations.iter_mut())
            .for_each(|a| dans_l_annotation(a, signer)),
        _ => {}
    }
}

impl GestePartage {
    pub(crate) fn signer_les_rideaux(&mut self, signer: Signer<'_>) {
        for e in &mut self.editions {
            if let EditionPartagee::Telle(edit) = e {
                dans_l_edition(edit, signer);
            }
        }
    }
}

impl Journal {
    /// Chaque rideau que la pile garde, défait ou à refaire.
    pub(crate) fn signer_les_rideaux(&mut self, signer: Signer<'_>) {
        for edit in (self.done.iter_mut().chain(&mut self.undone)).flat_map(|t| &mut t.edits) {
            dans_l_edition(edit, signer);
        }
    }

    /// Ce qu'on pouvait refaire, pris avant un geste qui ne doit rien effacer.
    pub(crate) fn prendre_le_refaisable(&mut self) -> Vec<Transaction> {
        std::mem::take(&mut self.undone)
    }

    /// Le geste du sommet, écrit, sort de la pile ; ce qu'on pouvait refaire revient.
    pub(crate) fn sortir_de_la_pile(&mut self, ecrit: bool, refaisable: Vec<Transaction>) {
        if ecrit {
            self.done.pop();
            self.oublier_le_sommet();
        }
        self.undone = refaisable;
    }
}
