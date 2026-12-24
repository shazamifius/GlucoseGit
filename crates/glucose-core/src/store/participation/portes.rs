//! **La porte d'un rideau personnel** : la membrane où il vit. Les autres ont la membrane sans savoir qu'il y est ; s'ils la
//! retirent, il ne doit ni disparaître, ni se montrer.

use crate::store::entree_du_rideau::ouverts_par;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::reste_ici::rideaux_personnels;
use crate::store::journal::{Edit, Slot};
use crate::store::Store;
use crate::types::{Annotation, MembraneCurtain, Project};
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
    rideaux_personnels(std::iter::once(a), None)
        .next()
        .is_some()
}

impl Store {
    /// **Un autre a retiré la membrane où vit mon rideau personnel** : elle revient, avec lui seul. Sans elle, plus rien ne
    /// dirait que son tableau est personnel : il deviendrait un onglet, et partirait chez tous.
    ///
    /// Retirée par moi, elle emporte le tableau de son rideau : il n'y a rien à rendre.
    pub(in crate::store) fn reposer_mes_portes(&mut self, perdues: Vec<Porte>) {
        let moi = self.proprietaire.clone();
        let (mut edits, mut revenues) = (Vec::new(), Vec::new());
        // Tous, avant d'en rendre une seule : le rideau suivant n'a pas encore retrouvé la sienne.
        let sans_entree: Vec<String> = (perdues.iter())
            .flat_map(|(_, note)| ouverts_par(note).map(str::to_string))
            .collect();
        for (tableau, mut note) in perdues {
            let notes = || self.project.boards.iter().flat_map(|b| &b.annotations);
            let encore: HashSet<&str> = (rideaux_personnels(notes(), None))
                .map(|c| c.id.as_str())
                .collect();
            let tableaux: HashSet<&str> =
                self.project.boards.iter().map(|b| b.id.as_str()).collect();
            let sans_porte = |c: &MembraneCurtain| {
                !encore.contains(c.id.as_str())
                    && c.board_id.as_deref().is_some_and(|t| tableaux.contains(t))
            };
            let miens: Vec<MembraneCurtain> =
                (rideaux_personnels(std::iter::once(&note), moi.as_deref()))
                    .filter(|c| sans_porte(c))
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
            edits.extend(self.rendre_la_porte(&tableau, note, miens, &sans_entree));
        }
        if edits.is_empty() {
            return;
        }
        if let Some(p) = self.partage.as_mut() {
            p.portes_reposees.append(&mut revenues);
        }
        self.ecrire_hors_de_la_pile(edits);
    }

    /// La membrane elle-même — ou, si celui qui l'avait retirée l'a déjà rendue, mes rideaux dans la sienne. Son tableau a pu
    /// partir avec elle : le premier onglet l'accueille, jamais un rideau (🐞 314).
    fn rendre_la_porte(
        &mut self,
        tableau: &str,
        note: Annotation,
        miens: Vec<MembraneCurtain>,
        sans_entree: &[String],
    ) -> Vec<Edit> {
        for b in self.project.boards.iter_mut() {
            let Some(i) = b.annotations.iter().position(|a| a.id() == note.id()) else {
                continue;
            };
            let avant = b.annotations[i].clone();
            let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] else {
                return Vec::new();
            };
            curtains.extend(miens);
            return vec![Edit::Annotation {
                board: b.id.clone(),
                slot: Slot::changed(i, avant, b.annotations[i].clone()),
            }];
        }
        let encore = self.project.boards.iter().position(|b| b.id == tableau);
        let (ou, neuf) = match encore {
            Some(ou) => (ou, None),
            None => {
                let sans_entree: Vec<&str> = sans_entree.iter().map(String::as_str).collect();
                self.un_onglet(&sans_entree)
            }
        };
        let neuf = neuf.map(|b| Edit::Board {
            slot: Slot::inserted(ou, b),
        });
        let b = &mut self.project.boards[ou];
        b.annotations.push(note.clone());
        let porte = Edit::Annotation {
            board: b.id.clone(),
            slot: Slot::inserted(b.annotations.len() - 1, note),
        };
        neuf.into_iter().chain([porte]).collect()
    }
}
