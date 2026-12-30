//! **Un déplacement s'écrit comme un déplacement, qui que ce soit qui l'ait fait** (🐞 529, fiche 702).
//!
//! La main écrit un pas et des rangs ([`Edit::Translation`], JRN-4). Une IA branchée sur une membrane voit ses gestes refaits
//! nœud par nœud (`enclos/rejouer.rs`) : chacun se recopiait entier, avant et après, tout son texte compris, dans l'histoire
//! du fichier et dans la salle. À la fin de son geste, ceux qui n'ont fait que bouger, d'un même pas, deviennent un pas.
//!
//! **Au bit près, ou pas du tout** : la loi du journal est essayée sur le nœud seul, à l'aller et au retour. Si elle ne rend
//! pas exactement les deux places, il garde sa case.
//!
//! **Jamais avant le juge** (ENCLOS-2) : un pas ne nomme personne, et c'est au nom qu'il voit si une IA sort de chez elle.

use super::edit::{appliquer_translation, Bouts, Edit};
use super::{Slot, Transaction};
use crate::monde::Ramenes;
use crate::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};
use std::mem::{discriminant, Discriminant};

/// De combien.
type Pas = (f64, f64);

/// Une case : sa liste, son tableau, son rang.
type Case = (Discriminant<Edit>, String, u32);

/// Ce qui a bougé dans une case.
#[derive(Clone, Copy)]
enum Quoi {
    Photo,
    Note,
    Dossier,
    /// Une flèche tenue par ce qui bouge : un bout, ou les deux sans ses points de passage.
    Bouts(Bouts),
}

impl Transaction {
    /// **Les cases qui n'ont fait que bouger deviennent des pas**, un par vecteur. À appeler sur un geste fondu.
    ///
    /// Un pas se range là où était sa première case. Les suivantes y remontent sans rien croiser : entre deux éditions qui
    /// décalent les rangs, une case déjà vue ne remonte plus, et deux cases différentes s'écrivent dans n'importe quel ordre.
    pub(super) fn regrouper_les_pas(&mut self) {
        let mut sortie: Vec<Edit> = Vec::with_capacity(self.edits.len());
        let mut pas: HashMap<(String, [u64; 2]), usize> = HashMap::new();
        let mut vues: HashSet<Case> = HashSet::new();
        for edit in self.edits.drain(..) {
            let Some(case) = sur_place(&edit) else {
                // Posé, retiré, ou d'un bloc : les rangs d'après ne sont plus ceux d'avant.
                pas.clear();
                vues.clear();
                sortie.push(edit);
                continue;
            };
            let (_, board, rang) = case.clone();
            let neuve = vues.insert(case);
            let bouge = if neuve { le_pas(&edit) } else { None };
            let Some((delta, quoi)) = bouge else {
                sortie.push(edit);
                continue;
            };
            let vecteur = [delta.0.to_bits(), delta.1.to_bits()];
            let k = *pas.entry((board.clone(), vecteur)).or_insert_with(|| {
                sortie.push(Edit::Translation {
                    board,
                    delta,
                    images: Vec::new(),
                    annotations: Vec::new(),
                    folders: Vec::new(),
                    bouts: Vec::new(),
                });
                sortie.len() - 1
            });
            joindre(&mut sortie[k], quoi, rang);
        }
        self.edits = sortie;
    }
}

/// La photo, la note ou le dossier que cette édition change sans décaler aucun rang.
fn sur_place(edit: &Edit) -> Option<Case> {
    fn reste<T>(slot: &Slot<T>) -> Option<usize> {
        (slot.before.is_some() && slot.after.is_some()).then_some(slot.index)
    }
    let (board, rang) = match edit {
        Edit::Image { board, slot } => (board, reste(slot)?),
        Edit::Annotation { board, slot } => (board, reste(slot)?),
        Edit::Folder { board, slot } => (board, reste(slot)?),
        _ => return None,
    };
    let rang = u32::try_from(rang).ok()?;
    Some((discriminant(edit), board.clone(), rang))
}

/// Ce rang suit ce pas.
fn joindre(translation: &mut Edit, quoi: Quoi, rang: u32) {
    let Edit::Translation {
        images,
        annotations,
        folders,
        bouts,
        ..
    } = translation
    else {
        return;
    };
    match quoi {
        Quoi::Photo => images.push(rang),
        Quoi::Note => annotations.push(rang),
        Quoi::Dossier => folders.push(rang),
        Quoi::Bouts(quels) => bouts.push((rang, quels)),
    }
}

/// **De combien, si cette case n'a fait que bouger.**
fn le_pas(edit: &Edit) -> Option<(Pas, Quoi)> {
    let (mut avant, mut apres) = (Board::new("", ""), Board::new("", ""));
    let essais = match edit {
        Edit::Image { slot, .. } => {
            let (a, b) = (slot.before.as_deref()?, slot.after.as_deref()?);
            avant.images.push(a.clone());
            apres.images.push(b.clone());
            vec![((b.x - a.x, b.y - a.y), Quoi::Photo)]
        }
        Edit::Folder { slot, .. } => {
            let (a, b) = (slot.before.as_deref()?, slot.after.as_deref()?);
            avant.folders.push(a.clone());
            apres.folders.push(b.clone());
            vec![((b.x - a.x, b.y - a.y), Quoi::Dossier)]
        }
        Edit::Annotation { slot, .. } => {
            let (a, b) = (slot.before.as_deref()?, slot.after.as_deref()?);
            avant.annotations.push(a.clone());
            apres.annotations.push(b.clone());
            pas_d_une_note(a, b)
        }
        _ => return None,
    };
    (essais.into_iter())
        .filter(|(pas, _)| *pas != (0.0, 0.0))
        .find(|(pas, quoi)| au_bit_pres((&avant, &apres), *pas, *quoi))
}

/// Les pas qu'une note a pu faire : entière, ou par ses bouts.
fn pas_d_une_note(a: &Annotation, b: &Annotation) -> Vec<(Pas, Quoi)> {
    let coin = (b.x() - a.x(), b.y() - a.y());
    let mut essais = vec![(coin, Quoi::Note)];
    if let (Annotation::Arrow { x2, y2, .. }, Annotation::Arrow { x2: c, y2: d, .. }) = (a, b) {
        let bouts = |origine, cible| Quoi::Bouts(Bouts { origine, cible });
        essais.push((coin, bouts(true, true)));
        essais.push((coin, bouts(true, false)));
        essais.push(((c - x2, d - y2), bouts(false, true)));
    }
    essais
}

/// Ce pas mène-t-il exactement de l'un à l'autre, et son opposé exactement de l'autre à l'un ?
fn au_bit_pres((avant, apres): (&Board, &Board), (dx, dy): Pas, quoi: Quoi) -> bool {
    let lui = |oui: bool| if oui { vec![0_u32] } else { Vec::new() };
    let images = lui(matches!(quoi, Quoi::Photo));
    let notes = lui(matches!(quoi, Quoi::Note));
    let dossiers = lui(matches!(quoi, Quoi::Dossier));
    let bouts = match quoi {
        Quoi::Bouts(quels) => vec![(0_u32, quels)],
        _ => Vec::new(),
    };
    let mene = |de: &Board, vers: &Board, pas: Pas| {
        let mut la = de.clone();
        let emporte = (&images[..], &notes[..], &dossiers[..], &bouts[..]);
        appliquer_translation(&mut la, pas, emporte, &mut Ramenes::default()) && la == *vers
    };
    let aller = mene(avant, apres, (dx, dy));
    let retour = mene(apres, avant, (-dx, -dy));
    aller && retour
}

#[cfg(test)]
#[path = "regrouper_tests.rs"]
mod tests;
