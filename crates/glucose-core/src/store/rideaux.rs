//! **Les rideaux d'une membrane** (fiche 277, un retour d'usage : « toute l'origine de pourquoi on fait un focal
//! avec les membranes ») : un canevas qu'on n'atteint que depuis le focus de sa membrane.
//!
//! Le modèle vient de Glucose Tauri (MEMB-3, `curtain_model`) : une membrane porte ses rideaux
//! (`MembraneCurtain`), chacun son propriétaire, sa visibilité, ses parts de l'écran (0,1 replié,
//! 0,9 déployé — le « 1/10e ») et **son tableau** (`board_id`). Ce tableau n'est pas un
//! onglet (`racines`) et vit tant que sa membrane vit (BOARDS-1 : `atteints` le suit depuis le
//! tableau qui la porte) ; retirer la membrane l'emporte dans le même geste.

use super::journal::{Edit, Slot};
use super::noms_de_tableaux::{ouvert_dit, ouvert_par};
use super::Store;
use crate::curtain_model::{can_see, create_curtain, CurtainOwner};
use crate::error::{CoreError, CoreResult};
use crate::types::{Annotation, Board, MembraneCurtain};

/// La part des rideaux quand la membrane n'en a pas fixé (1/10), et ses bornes (1/20, 1/2).
pub const PART_PAR_DEFAUT: f64 = 0.1;
pub const PART_MIN: f64 = 0.05;
pub const PART_MAX: f64 = 0.5;

/// Les tableaux des rideaux des membranes de ce tableau : ce qu'on atteint par elles (BOARDS-1).
pub(super) fn rideaux_du_tableau(tableau: &Board) -> impl Iterator<Item = &str> {
    tableau
        .annotations
        .iter()
        .flat_map(|a| match a {
            Annotation::Membrane { curtains, .. } => curtains.as_slice(),
            _ => &[],
        })
        .filter_map(|c| c.board_id.as_deref())
}

/// **Les portes des rideaux de ce tableau** : chaque tableau de rideau, et la membrane qui l'ouvre
/// — ce que la pile des portes suit, comme les dossiers (RIDEAU-2).
pub(super) fn portes_des_rideaux(tableau: &Board) -> impl Iterator<Item = (&str, &str)> {
    tableau.annotations.iter().flat_map(|a| match a {
        Annotation::Membrane { id, curtains, .. } => (curtains.iter())
            .filter_map(|c| Some((c.board_id.as_deref()?, id.as_str())))
            .collect::<Vec<_>>(),
        _ => Vec::new(),
    })
}

/// **Le nom de la porte `porte` du tableau `parent`**, qui ouvre `enfant` : celui d'un dossier ;
/// pour une membrane, le propriétaire du rideau puis son titre (« rideau de Lina · Groupe ») — sans
/// lui, le fil dirait le nom de la membrane, comme si l'on était dans son focus ; lui d'abord, que
/// la troncature du fil ne mange pas. `"?"` si la
/// porte a disparu : un chemin à trou serait pire qu'un chemin incertain.
pub(super) fn nom_de_la_porte(boards: &[Board], parent: &str, porte: &str, enfant: &str) -> String {
    let Some(b) = boards.iter().find(|b| b.id == parent) else {
        return "?".into();
    };
    if let Some(f) = b.folders.iter().find(|f| f.id == porte) {
        return f.name.clone();
    }
    match b.annotation(porte) {
        Some(Annotation::Membrane { text, curtains, .. }) => {
            let titre = text.as_deref().unwrap_or_default();
            let rideau = curtains
                .iter()
                .find(|c| c.board_id.as_deref() == Some(enfant));
            match rideau {
                Some(c) if !titre.is_empty() => format!("rideau de {} · {titre}", c.owner_name),
                Some(c) => format!("rideau de {}", c.owner_name),
                None => "?".into(),
            }
        }
        _ => "?".into(),
    }
}

impl Store {
    /// **Les rideaux de cette membrane** qui ont un tableau, dans leur ordre ; ceux sans tableau
    /// (des notes de Tauri) n'y sont pas.
    pub fn rideaux_de(&self, membrane: &str) -> Vec<&MembraneCurtain> {
        let curtains = self
            .project
            .boards
            .iter()
            .find_map(|b| match b.annotation(membrane) {
                Some(Annotation::Membrane { curtains, .. }) => Some(curtains),
                _ => None,
            });
        (curtains.into_iter().flatten())
            .filter(|c| c.board_id.is_some())
            .collect()
    }

    /// **Les rideaux qu'on peut montrer dans cette membrane** (🐞 145) — le seul lecteur des
    /// languettes, de la bande et de `Ctrl+Y` : ceux dont on a le tableau, et que ce tableau dit être ici
    /// ([`Store::mon_rideau`]) ou que leur fiche montre à tous (`can_see`). Le nom tapé dans « Collaborer » n'en cache
    /// aucun (🐞 315) : le fichier d'un autre, copié ici, montre ses rideaux fermés, au nom de qui les a faits.
    ///
    /// Une languette qui n'ouvrirait rien n'existe pas : un rideau personnel d'un autre parti avant PARTAGE-3, un
    /// rideau partagé dont le tableau n'est pas encore arrivé.
    pub fn rideaux_montrables(&self, membrane: &str) -> Vec<&MembraneCurtain> {
        let moi = self.proprietaire.as_deref();
        let montrable = |c: &MembraneCurtain| {
            let t = c.board_id.as_deref().unwrap_or_default();
            let la = self.project.boards.iter().any(|b| b.id == t);
            la && (self.mon_rideau(t).is_some() || moi.is_none_or(|m| can_see(c, m)))
        };
        (self.rideaux_de(membrane).into_iter())
            .filter(|c| montrable(c))
            .collect()
    }

    /// **La part de l'écran que prennent les rideaux de cette membrane** (le « 1/10e ») :
    /// celle de son premier rideau, 1/10 si aucun ne l'a fixée ; toujours dans [`PART_MIN`, `PART_MAX`].
    pub fn part_des_rideaux(&self, membrane: &str) -> f64 {
        let part = (self.rideaux_de(membrane).first())
            .and_then(|c| c.collapsed_ratio)
            .unwrap_or(PART_PAR_DEFAUT);
        part.clamp(PART_MIN, PART_MAX)
    }

    /// **Règle la part des rideaux** de cette membrane (bornée à [`PART_MIN`, `PART_MAX`]), pour
    /// tous ses rideaux, en un geste : un `Ctrl+Z` la rend. `false` si rien ne change (la même part,
    /// ou aucun rideau pour la porter).
    pub fn regler_la_part_des_rideaux(&mut self, membrane: &str, part: f64) -> bool {
        if !part.is_finite() {
            return false;
        }
        let part = part.clamp(PART_MIN, PART_MAX);
        let Some((porteur, i)) = (self.project.boards.iter()).find_map(|b| {
            let i = b.annotations.iter().position(|a| a.id() == membrane)?;
            matches!(b.annotations[i], Annotation::Membrane { .. }).then(|| (b.id.clone(), i))
        }) else {
            return false;
        };
        if self.rideaux_de(membrane).is_empty() || self.part_des_rideaux(membrane) == part {
            return false;
        }
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == porteur) else {
            return false;
        };
        let avant = b.annotations[i].clone();
        if let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] {
            for c in curtains.iter_mut() {
                c.collapsed_ratio = Some(part);
            }
        }
        let edit = Edit::Annotation {
            board: porteur,
            slot: Slot::changed(i, avant, b.annotations[i].clone()),
        };
        self.record_as_one_gesture(vec![edit]);
        true
    }

    /// **La membrane dont ce tableau est un rideau** : le tableau qui la porte, et elle.
    pub fn membrane_du_rideau(&self, tableau: &str) -> Option<(&str, &str)> {
        self.project.boards.iter().find_map(|b| {
            b.annotations.iter().find_map(|a| match a {
                Annotation::Membrane { id, curtains, .. }
                    if curtains
                        .iter()
                        .any(|c| c.board_id.as_deref() == Some(tableau)) =>
                {
                    Some((b.id.as_str(), id.as_str()))
                }
                _ => None,
            })
        })
    }

    /// **Remet à jour le propriétaire de ses rideaux** quand il change de nom ou de couleur (🐞 82) :
    /// chaque rideau garde une copie du nom et de la couleur de celui qui l'a créé, que la bande
    /// lit (« rideau de … ») ; sans cela, elle montrait pour toujours l'ancien. Tous les rideaux
    /// d'`ancien_id`, de tous les tableaux, écrits en un seul geste ; rend combien ont changé (0 : rien
    /// n'est enregistré). **`Ctrl+Z` ne le défait pas**, et ne rend jamais l'ancien nom
    /// (`journal/signataires.rs`).
    pub fn changer_le_proprietaire(&mut self, ancien_id: &str, nouveau: &CurtainOwner) -> usize {
        let (appareil, lecteur) = (self.appareil.clone(), self.lecteur());
        let attendent: Vec<String> = (self.project.boards.iter())
            .filter(|b| self.reprise_demandee(&b.id))
            .map(|b| b.id.clone())
            .collect();
        // Ouvert depuis un autre appareil, c'est à lui de changer sa fiche ; repris bientôt, elle ne part plus. Un lecteur ne dit
        // rien à la salle, et ses rideaux fermés sont à lui.
        let a_signer = |c: &MembraneCurtain| {
            let ouvert = c.board_id.as_deref().and_then(ouvert_dit);
            let y_ecrit =
                |r: &str| !lecteur && ouvert_par(r, &appareil) && !attendent.iter().any(|a| a == r);
            c.owner_id == ancien_id && ouvert.is_none_or(y_ecrit)
        };
        let a_changer = |c: &MembraneCurtain| {
            a_signer(c)
                && (c.owner_id != nouveau.id
                    || c.owner_name != nouveau.name
                    || c.owner_color != nouveau.color)
        };
        let signer = |c: &mut MembraneCurtain| {
            if a_signer(c) {
                c.owner_id.clone_from(&nouveau.id);
                c.owner_name.clone_from(&nouveau.name);
                c.owner_color.clone_from(&nouveau.color);
            }
        };
        let mut edits = Vec::new();
        let mut changes = 0;
        for b in &mut self.project.boards {
            for i in 0..b.annotations.len() {
                let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] else {
                    continue;
                };
                let combien = curtains.iter().filter(|c| a_changer(c)).count();
                if combien == 0 {
                    continue;
                }
                changes += combien;
                let avant = b.annotations[i].clone();
                if let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] {
                    curtains.iter_mut().for_each(signer);
                }
                edits.push(Edit::Annotation {
                    board: b.id.clone(),
                    slot: Slot::changed(i, avant, b.annotations[i].clone()),
                });
            }
        }
        match lecteur {
            true => self.sans_le_dire(|s| s.record_as_one_gesture(edits)),
            false => self.ecrire_hors_de_la_pile(edits),
        }
        self.journal.signer_les_rideaux(&signer);
        if let Some(p) = &mut self.partage {
            p.signer_les_rideaux(&signer);
        }
        changes
    }

    /// Écrit ces éditions dans l'histoire, et les fait partir si le canevas est partagé, sans que
    /// `Ctrl+Z` les défasse ni que `Ctrl+Y` oublie rien. Dans un geste ouvert, elles en sont.
    pub(super) fn ecrire_hors_de_la_pile(&mut self, edits: Vec<Edit>) {
        if !edits.is_empty() {
            self.hors_de_la_pile(|s| s.record_as_one_gesture(edits));
        }
    }

    /// Le même, pour un geste qui s'écrit tout seul.
    pub(super) fn hors_de_la_pile(&mut self, ecrire: impl FnOnce(&mut Self)) {
        if self.journal.is_open() {
            return ecrire(self);
        }
        self.partager_les_gestes();
        let avant = self.rang_d_annulation();
        let ici = self.journal.prendre_le_refaisable();
        let partage = self.partage.as_mut().map(|p| p.prendre_le_refaisable());
        ecrire(self);
        self.partager_les_gestes();
        // Un lecteur n'écrit pas : son geste est refusé, et rien n'est entré dans la pile.
        let ecrit = self.rang_d_annulation() > avant;
        self.journal.sortir_de_la_pile(ecrit, ici);
        if let (Some(p), Some(refaisable)) = (&mut self.partage, partage) {
            p.sortir_de_la_pile(ecrit, refaisable);
        }
    }

    /// **Crée un rideau à cette membrane**, à `proprietaire`, avec son tableau neuf, en un geste
    /// qu'un `Ctrl+Z` retire en entier ; rend l'identifiant du tableau. Privé, et seul son
    /// propriétaire l'écrit (les défauts de Tauri, `create_curtain`).
    pub fn creer_un_rideau(
        &mut self,
        membrane: &str,
        proprietaire: CurtainOwner,
        instant: i64,
    ) -> CoreResult<String> {
        let (porteur, i) = (self.project.boards.iter())
            .find_map(|b| {
                let i = b.annotations.iter().position(|a| a.id() == membrane)?;
                matches!(b.annotations[i], Annotation::Membrane { .. }).then(|| (b.id.clone(), i))
            })
            .ok_or_else(|| CoreError::AnnotationNotFound(membrane.to_string()))?;
        let (rideau_id, tableau_id) = (self.generate_id("curtain"), self.nommer_un_rideau());
        let mut rideau = create_curtain(rideau_id, proprietaire, instant);
        rideau.collapsed_ratio = self
            .rideaux_de(membrane)
            .first()
            .and_then(|c| c.collapsed_ratio);
        rideau.board_id = Some(tableau_id.clone());
        let tableau = Board::new(&tableau_id, "Rideau");
        let at = self.project.boards.len();
        self.project.boards.push(tableau.clone());
        let mut edits = vec![Edit::Board {
            slot: Slot::inserted(at, tableau),
        }];
        if let Some(b) = self.project.boards.iter_mut().find(|b| b.id == porteur) {
            let avant = b.annotations[i].clone();
            if let Annotation::Membrane { curtains, .. } = &mut b.annotations[i] {
                curtains.push(rideau);
            }
            edits.push(Edit::Annotation {
                board: porteur,
                slot: Slot::changed(i, avant, b.annotations[i].clone()),
            });
        }
        self.record_as_one_gesture(edits);
        // Refusé, le geste s'est défait : `rideau_retenu`, `rideau_refuse` ou le lecteur disent pourquoi.
        let ne = self.board(&tableau_id).is_some();
        ne.then_some(tableau_id)
            .ok_or_else(|| CoreError::InvalidOperation("un rideau ne se crée pas ici".into()))
    }
}

#[cfg(test)]
mod tests;
