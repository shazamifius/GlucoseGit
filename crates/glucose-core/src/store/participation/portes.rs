//! **La porte d'un rideau personnel** : la membrane où il vit. Les autres ont la membrane sans savoir qu'il y est ; s'ils la
//! retirent, il ne doit ni disparaître, ni se montrer.

use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::{Edit, Slot};
use crate::store::rideau_ouvert::fiches_de;
use crate::store::Store;
use crate::types::{Annotation, CurtainVisibility, MembraneCurtain, Project};
use std::collections::HashSet;

/// Une membrane qui porte des rideaux, et le tableau où elle est.
pub(in crate::store) type Porte = (String, Annotation);

/// Celles d'un document.
pub(in crate::store) fn portes_de(p: &Project) -> Vec<Porte> {
    let notes = (p.boards.iter()).flat_map(|b| b.annotations.iter().map(|a| (b.id.clone(), a)));
    (notes.filter(|(_, a)| porte_un_rideau(a)))
        .map(|(b, a)| (b, a.clone()))
        .collect()
}

/// Celles que ce geste veut poser. **Il se refait morceau par morceau** : la membrane retirée entre-temps par un autre, le
/// tableau du rideau revient sans sa fiche — un onglet de plus, qui partait chez tous.
pub(super) fn portes_voulues(geste: &GestePartage) -> impl Iterator<Item = Porte> + '_ {
    (geste.editions.iter()).filter_map(|e| porte_voulue(e).map(|(b, a)| (b.to_string(), a.clone())))
}

fn porte_voulue(e: &EditionPartagee) -> Option<(&str, &Annotation)> {
    let EditionPartagee::Telle(Edit::Annotation { board, slot }) = e else {
        return None;
    };
    let note = slot.after.as_deref().filter(|a| porte_un_rideau(a))?;
    Some((board, note))
}

/// **Ce qui se défera de ce geste, ses portes comprises** : celle qui n'a pas pu se poser (la membrane n'était plus là) reste
/// voulue. Sans elle, défaire puis refaire rendait le tableau du rideau seul.
pub(super) fn avec_ses_portes(fait: &GestePartage, voulu: &GestePartage) -> GestePartage {
    let mut entier = fait.clone();
    let posee = |id: &str| portes_voulues(fait).any(|(_, a)| a.id() == id);
    let manquent = (voulu.editions.iter())
        .filter(|e| porte_voulue(e).is_some_and(|(_, a)| !posee(a.id())))
        .cloned();
    entier.editions.extend(manquent);
    entier
}

fn porte_un_rideau(a: &Annotation) -> bool {
    fiches_de(a).iter().any(|c| c.board_id.is_some())
}

/// Un rideau à moi — ou personnel, si l'on ne sait pas qui l'on est.
fn est_le_mien(c: &MembraneCurtain, moi: Option<&str>) -> bool {
    moi.map_or(c.visibility == CurtainVisibility::Private, |m| {
        c.owner_id == m
    })
}

impl Store {
    /// **Un autre a retiré la membrane où vit mon rideau** : elle revient, avec lui seul. Sans elle, plus rien ne mènerait à son
    /// tableau, qui deviendrait un onglet. Personnel, celui qui la retirait ne savait pas qu'il y était ; ouvert, il ne l'avait
    /// pas encore reçu : sinon, son geste retire aussi le tableau, et il n'y a rien à rendre.
    ///
    /// Retirée par moi, elle emporte le tableau de son rideau : il n'y a rien à rendre.
    pub(in crate::store) fn reposer_mes_portes(&mut self, perdues: Vec<Porte>) {
        let moi = self.proprietaire.clone();
        let (mut edits, mut revenues) = (Vec::new(), Vec::new());
        for (tableau, mut note) in perdues {
            let notes = || self.project.boards.iter().flat_map(|b| &b.annotations);
            let ouverts: HashSet<&str> = (notes().flat_map(fiches_de))
                .filter_map(|c| c.board_id.as_deref())
                .collect();
            let tableaux: HashSet<&str> =
                self.project.boards.iter().map(|b| b.id.as_str()).collect();
            let sans_porte = |c: &MembraneCurtain| {
                let tableau = c.board_id.as_deref();
                tableau.is_some_and(|t| tableaux.contains(t) && !ouverts.contains(t))
            };
            let miens: Vec<MembraneCurtain> = (fiches_de(&note).iter())
                .filter(|c| est_le_mien(c, moi.as_deref()) && sans_porte(c))
                .cloned()
                .collect();
            let Annotation::Membrane { curtains, .. } = &mut note else {
                continue;
            };
            if miens.is_empty() {
                continue;
            }
            curtains.clone_from(&miens);
            revenues.push(note.id().to_string());
            edits.extend(self.rendre_la_porte(&tableau, note, miens));
        }
        if edits.is_empty() {
            return;
        }
        if let Some(p) = self.partage.as_mut() {
            p.portes_reposees.append(&mut revenues);
        }
        self.ecrire_hors_de_la_pile(edits);
    }

    /// **Reposée loin de la sienne, une porte est neuve et sans titre** : ce que la membrane disait était dans un tableau que ceux
    /// d'ici n'ont peut-être jamais vu.
    fn une_porte_neuve(&mut self, note: &Annotation) -> Annotation {
        let b = note.bounds();
        let id = self.generate_id("membrane");
        let mut neuve = Annotation::membrane(&id, b.left, b.top, b.width, b.height);
        if let (
            Annotation::Membrane { curtains, .. },
            Annotation::Membrane {
                curtains: miens, ..
            },
        ) = (&mut neuve, note)
        {
            curtains.clone_from(miens);
        }
        neuve
    }

    /// La membrane elle-même — ou, si celui qui l'avait retirée l'a déjà rendue, mes rideaux dans la sienne. Son tableau a pu
    /// partir avec elle : le premier l'accueille.
    fn rendre_la_porte(
        &mut self,
        tableau: &str,
        note: Annotation,
        miens: Vec<MembraneCurtain>,
    ) -> Option<Edit> {
        let boards = &mut self.project.boards;
        for b in boards.iter_mut() {
            let Some(i) = b.annotations.iter().position(|a| a.id() == note.id()) else {
                continue;
            };
            let avant = b.annotations[i].clone();
            let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] else {
                return None;
            };
            curtains.extend(miens);
            return Some(Edit::Annotation {
                board: b.id.clone(),
                slot: Slot::changed(i, avant, b.annotations[i].clone()),
            });
        }
        let la = boards.iter().position(|b| b.id == tableau);
        let note = match la {
            Some(_) => note,
            None => self.une_porte_neuve(&note),
        };
        let b = self.project.boards.get_mut(la.unwrap_or(0))?;
        b.annotations.push(note.clone());
        Some(Edit::Annotation {
            board: b.id.clone(),
            slot: Slot::inserted(b.annotations.len() - 1, note),
        })
    }
}
