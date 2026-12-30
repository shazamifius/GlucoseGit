//! **La porte d'un rideau personnel** : la membrane où il vit. Les autres ont la membrane sans savoir qu'il y est ; s'ils la
//! retirent, il ne doit ni disparaître, ni se montrer.

use crate::store::boards::racines;
use crate::store::journal::partage::{EditionPartagee, GestePartage};
use crate::store::journal::portes_ouvertes::{rendre_la_porte, sans_porte, Porte};
use crate::store::journal::Edit;
use crate::store::noms_de_tableaux::est_d_ici;
use crate::store::rideau_ouvert::fiches_de;
use crate::store::Store;
use crate::types::{Annotation, CurtainVisibility, MembraneCurtain, Project};
use std::collections::HashMap;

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

/// La membrane d'un rideau que cette édition pose **ou retire** : ce qu'elle retire, son inverse le pose.
pub(super) fn porte_touchee(e: &EditionPartagee) -> Option<&str> {
    let EditionPartagee::Telle(Edit::Annotation { slot, .. }) = e else {
        return None;
    };
    let notes = [slot.after.as_deref(), slot.before.as_deref()];
    let porte = notes.into_iter().flatten().find(|a| porte_un_rideau(a))?;
    Some(porte.id())
}

/// **Ce qui se défera de ce geste, ses portes comprises** : celle qui n'a pas pu se poser, ou se retirer (la membrane n'était
/// plus là), reste voulue. Sans elle, défaire puis refaire rendait le tableau du rideau seul.
pub(super) fn avec_ses_portes(fait: &GestePartage, voulu: &GestePartage) -> GestePartage {
    let mut entier = fait.clone();
    let touchee = |id: &str| fait.editions.iter().any(|e| porte_touchee(e) == Some(id));
    let manquent = (voulu.editions.iter())
        .filter(|e| porte_touchee(e).is_some_and(|id| !touchee(id)))
        .cloned();
    entier.editions.extend(manquent);
    entier
}

/// **La dernière porte de chaque rideau, telle que l'histoire l'a vue** : une version d'avant pouvait la perdre (🐞 387), et le
/// geste qui l'a retirée la dit encore.
#[derive(Debug, Clone, Default)]
pub struct PortesVues(HashMap<String, Porte>);

impl PortesVues {
    /// Ce que ces éditions disent des portes : ce qu'elles posent et ce qu'elles retirent.
    pub fn suivre(&mut self, edits: &[Edit]) {
        for e in edits {
            match e {
                Edit::Annotation { board, slot } => {
                    for note in [&slot.before, &slot.after].into_iter().flatten() {
                        self.voir(board, note);
                    }
                }
                Edit::Board { slot } => {
                    for b in [&slot.before, &slot.after].into_iter().flatten() {
                        b.annotations.iter().for_each(|a| self.voir(&b.id, a));
                    }
                }
                _ => {}
            }
        }
    }

    fn voir(&mut self, tableau: &str, note: &Annotation) {
        for t in fiches_de(note).iter().filter_map(|c| c.board_id.clone()) {
            (self.0).insert(t, (tableau.to_string(), note.clone()));
        }
    }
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
    /// **Mes rideaux devenus des onglets retrouvent leur membrane** : celle que l'histoire a vue la dernière, là où elle est
    /// aujourd'hui, ou remise à sa place. Un rideau qu'on a rangé depuis dans un dossier s'ouvre : il y reste. Rend leur nombre.
    pub fn rendre_les_portes_perdues(&mut self, vues: &PortesVues) -> usize {
        let perdus = |s: &Self| {
            let mut onglets = racines(&s.project.boards);
            onglets.retain(|t| est_d_ici(t));
            onglets
        };
        let avant = perdus(self);
        let portes = avant.iter().filter_map(|t| {
            let (tableau, mut note) = vues.0.get(t)?.clone();
            if let Annotation::Membrane { curtains, .. } = &mut note {
                curtains.retain(|c| c.board_id.as_ref() == Some(t));
            }
            Some((tableau, note))
        });
        self.reposer_mes_portes(portes.collect());
        let rendues = avant.len() - perdus(self).len();
        if rendues > 0 {
            self.settle_navigation();
            self.bump_version();
        }
        rendues
    }

    /// **Un autre a retiré la membrane où vit mon rideau** : elle revient, avec lui seul. Sans elle, plus rien ne mènerait à son
    /// tableau, qui deviendrait un onglet. Celui qui la retirait ne savait pas qu'il y était. Celle d'un rideau ouvert revient
    /// d'elle-même, chez tous (`journal/portes_ouvertes.rs`).
    ///
    /// Retirée par moi, elle emporte le tableau de son rideau : il n'y a rien à rendre.
    pub(in crate::store) fn reposer_mes_portes(&mut self, perdues: Vec<Porte>) {
        let moi = self.proprietaire.clone();
        let (mut edits, mut revenues) = (Vec::new(), Vec::new());
        for (tableau, mut note) in perdues {
            let miens: Vec<MembraneCurtain> = (sans_porte(&self.project, &note).into_iter())
                .filter(|c| est_le_mien(c, moi.as_deref()))
                .collect();
            let Annotation::Membrane { curtains, .. } = &mut note else {
                continue;
            };
            if miens.is_empty() {
                continue;
            }
            curtains.clone_from(&miens);
            revenues.push(note.id().to_string());
            edits.extend(rendre_la_porte(&mut self.project, &tableau, note, miens));
        }
        if edits.is_empty() {
            return;
        }
        if let Some(p) = self.partage.as_mut() {
            p.portes_reposees.append(&mut revenues);
        }
        // Un lecteur n'écrit pas dans la salle ; chez lui, son rideau garde sa porte.
        match self.lecteur() {
            true => self.sans_le_dire(|s| s.record_as_one_gesture(edits)),
            false => self.ecrire_hors_de_la_pile(edits),
        }
    }
}
