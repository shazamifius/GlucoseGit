//! **Un nœud n'existe qu'une fois, au retour aussi.** Pendant mon absence, j'ai rangé un nœud dans un dossier, et un autre l'a changé
//! là où il était. Tableau par tableau, la fusion garde les deux : un retrait n'efface pas le travail d'en face, et une pose reste. Le
//! nœud vivait alors deux fois sous le même nom ; ranger le second mettait ce nom deux fois dans un tableau (le singe, graine
//! 90207545875528).
//!
//! En direct, ce qu'un autre a rangé reste rangé (🐞 372). Ici de même :
//!
//! | où il est ici | où il est dans la salle | ce qu'il devient |
//! |---|---|---|
//! | ailleurs | à sa place, changé | rangé là où je l'ai mis, avec ce que l'autre y a changé |
//! | ailleurs | rangé au même endroit | un seul, à la place que la salle lui a donnée, avec ce que chacun y a changé |
//! | à sa place, changé | ailleurs | là où l'autre l'a mis, avec ce que j'y ai changé (🐞 577) |
//! | ailleurs | ailleurs encore | là où la salle l'a mis ; mes mots neufs se posent à côté, comme dans tout conflit |
//!
//! La fusion reçoit donc trois documents où il n'a qu'une place, et sa règle ne change pas.

use super::fusion_projet::FusionDuDocument;
use super::par_propriete::ParPropriete;
use super::partage::Nomme;
use super::{Edit, Slot};
use crate::types::{Annotation, Board, BoardImage, CanvasFolder, Project};
use std::borrow::Cow;
use std::collections::HashMap;

/// Les trois documents d'une fusion ; aucun ne se copie tant que rien n'a deux places.
pub(super) struct Trois<'a> {
    pub ancetre: Cow<'a, Project>,
    pub ici: Cow<'a, Project>,
    pub la_bas: Cow<'a, Project>,
}

/// Un nœud qui vit dans un tableau, et peut en changer.
trait Loge: Nomme + ParPropriete {
    fn de(b: &Board) -> &Vec<Self>;
    fn de_mut(b: &mut Board) -> &mut Vec<Self>;
    fn edition(board: String, slot: Slot<Self>) -> Edit;
    /// Prend la place de l'autre version : ses coordonnées et sa membrane, qui n'ont de sens que dans son tableau.
    fn prendre_la_place_de(&mut self, autre: &Self);
}

/// Un nœud rangé, ici ou là-bas : son nom, le tableau où il est ici, et ce que la salle en a fait.
struct Range {
    nom: String,
    ici: String,
    salle: Salle,
}

enum Salle {
    /// Elle l'a gardé dans ce tableau, et changé.
    Change(String),
    /// Elle l'a rangé au même endroit que moi ; il était dans ce tableau.
    Pareil(String),
    /// Elle l'a rangé dans ce tableau ; je ne l'ai pas bougé du mien.
    Emporte(String),
    /// Elle l'a rangé ailleurs que moi, et l'emporte.
    Ailleurs,
}

impl<'a> Trois<'a> {
    pub(super) fn de(ancetre: &'a Project, ici: &'a Project, la_bas: &'a Project) -> Self {
        Self {
            ancetre: Cow::Borrowed(ancetre),
            ici: Cow::Borrowed(ici),
            la_bas: Cow::Borrowed(la_bas),
        }
    }

    /// **Chaque nœud n'a plus qu'une place** : ce qui part de la salle pour cela se dit dans `f`, avant tout le reste.
    pub(super) fn une_seule_place(&mut self, f: &mut FusionDuDocument) {
        self.accorder::<BoardImage>(f);
        self.accorder::<Annotation>(f);
        self.accorder::<CanvasFolder>(f);
    }

    fn accorder<T: Loge>(&mut self, f: &mut FusionDuDocument) {
        for d in self.ranges_ici::<T>() {
            match &d.salle {
                Salle::Change(garde) => self.ranger_le_sien::<T>(f, &d, garde),
                Salle::Pareil(avant) => self.dire_le_passe::<T>(&d, avant),
                Salle::Emporte(la) => self.suivre_le_sien::<T>(f, &d, la),
                Salle::Ailleurs => {
                    retirer::<T>(self.ici.to_mut(), &d.ici, &d.nom);
                    f.conflits.push(d.nom);
                }
            }
        }
    }

    /// Le nœud que la salle a gardé et changé quitte son tableau, et ses changements viennent là où je l'ai rangé.
    fn ranger_le_sien<T: Loge>(&mut self, f: &mut FusionDuDocument, d: &Range, garde: &str) {
        let avant = retirer::<T>(self.ancetre.to_mut(), garde, &d.nom);
        let change = retirer::<T>(self.la_bas.to_mut(), garde, &d.nom);
        let ici = trouver::<T>(self.ici.to_mut(), &d.ici, &d.nom);
        let (Some((_, mut avant)), Some((rang, mut change)), Some(ici)) = (avant, change, ici)
        else {
            return;
        };
        let slot = Slot::removed(rang, change.clone());
        f.a_envoyer.push(T::edition(garde.to_string(), slot));
        avant.prendre_la_place_de(ici);
        change.prendre_la_place_de(ici);
        let (fondu, pris) = T::fondre(ici, &avant, &change);
        *ici = fondu;
        if !pris.is_empty() {
            f.croises.push((d.nom.clone(), pris));
        }
    }

    /// Le nœud qu'elle a rangé quitte mon tableau, et ce que j'y ai changé le suit là où elle l'a mis.
    fn suivre_le_sien<T: Loge>(&mut self, f: &mut FusionDuDocument, d: &Range, la: &str) {
        let avant = trouver::<T>(self.ancetre.to_mut(), &d.ici, &d.nom).cloned();
        let mien = retirer::<T>(self.ici.to_mut(), &d.ici, &d.nom);
        let boards = &mut self.la_bas.to_mut().boards;
        let siens = (boards.iter_mut().find(|b| b.id == la)).map(|b| T::de_mut(b));
        let (Some(mut avant), Some((_, mut mien)), Some(siens)) = (avant, mien, siens) else {
            return;
        };
        let Some(rang) = siens.iter().position(|n| n.nom() == d.nom) else {
            return;
        };
        avant.prendre_la_place_de(&siens[rang]);
        mien.prendre_la_place_de(&siens[rang]);
        let (fondu, pris) = T::fondre(&mien, &avant, &siens[rang]);
        if fondu != siens[rang] {
            let slot = Slot::changed(rang, siens[rang].clone(), fondu.clone());
            f.a_envoyer.push(T::edition(la.to_string(), slot));
            siens[rang] = fondu;
        }
        if !pris.is_empty() {
            f.croises.push((d.nom.clone(), pris));
        }
    }

    /// Rangé au même endroit par les deux : le passé l'y met aussi, à ma place. Sans lui, c'étaient deux nœuds sans passé commun.
    fn dire_le_passe<T: Loge>(&mut self, d: &Range, avant: &str) {
        let Some((_, mut passe)) = retirer::<T>(self.ancetre.to_mut(), avant, &d.nom) else {
            return;
        };
        if let Some(ici) = trouver::<T>(self.ici.to_mut(), &d.ici, &d.nom) {
            passe.prendre_la_place_de(ici);
        }
        let boards = &mut self.ancetre.to_mut().boards;
        if let Some(b) = boards.iter_mut().find(|b| b.id == d.ici) {
            T::de_mut(b).push(passe);
        }
    }

    /// Les nœuds rangés d'un côté et touchés de l'autre, dans l'ordre du document d'ici.
    fn ranges_ici<T: Loge>(&self) -> Vec<Range> {
        let (avant, la_bas) = (places::<T>(&self.ancetre), places::<T>(&self.la_bas));
        let mut ranges = Vec::new();
        for b in &self.ici.boards {
            for n in T::de(b) {
                let vide = Vec::new();
                let passe = avant.get(n.nom()).unwrap_or(&vide);
                let Some(la) = la_bas.get(n.nom()) else {
                    continue;
                };
                if let Some(salle) = self.sort_de(&b.id, passe, la) {
                    ranges.push(Range {
                        nom: n.nom().to_string(),
                        ici: b.id.clone(),
                        salle,
                    });
                }
            }
        }
        ranges
    }

    /// Ce que la salle a fait d'un nœud qui est ici dans le tableau `ici`. Rien si la fusion ordinaire suffit.
    fn sort_de<T: Loge>(
        &self,
        ici: &str,
        passe: &[(&str, &T)],
        la: &[(&str, &T)],
    ) -> Option<Salle> {
        if la.iter().any(|(id, _)| *id == ici) {
            let deja_la = passe.iter().any(|(id, _)| *id == ici);
            let (quitte, _) = passe.first().filter(|_| !deja_la)?;
            return Some(Salle::Pareil(quitte.to_string()));
        }
        let (tableau, change) = la[0];
        let Some((_, avant)) = passe.iter().find(|(id, _)| *id == tableau) else {
            let pas_bouge = passe.iter().any(|(id, _)| *id == ici);
            return Some(if pas_bouge {
                Salle::Emporte(tableau.to_string())
            } else {
                Salle::Ailleurs
            });
        };
        // Elle a retiré le tableau où je l'ai rangé : il n'y serait plus. Il reste où elle l'a.
        let a = |p: &Project| p.boards.iter().any(|b| b.id == ici);
        let parti = a(&self.ancetre) && !a(&self.la_bas);
        // Elle ne l'a pas touché : mon rangement part tel quel.
        (*avant != change && !parti).then(|| Salle::Change(tableau.to_string()))
    }
}

/// Où vit chaque nœud de ce document.
fn places<T: Loge>(p: &Project) -> HashMap<&str, Vec<(&str, &T)>> {
    let mut places: HashMap<&str, Vec<(&str, &T)>> = HashMap::new();
    for b in &p.boards {
        for n in T::de(b) {
            places.entry(n.nom()).or_default().push((&b.id, n));
        }
    }
    places
}

fn trouver<'a, T: Loge>(p: &'a mut Project, board: &str, nom: &str) -> Option<&'a mut T> {
    let b = p.boards.iter_mut().find(|b| b.id == board)?;
    T::de_mut(b).iter_mut().find(|n| n.nom() == nom)
}

/// Le retire de ce tableau : son rang, et lui.
fn retirer<T: Loge>(p: &mut Project, board: &str, nom: &str) -> Option<(usize, T)> {
    let b = p.boards.iter_mut().find(|b| b.id == board)?;
    let rang = T::de(b).iter().position(|n| n.nom() == nom)?;
    Some((rang, T::de_mut(b).remove(rang)))
}

impl Loge for BoardImage {
    fn de(b: &Board) -> &Vec<Self> {
        &b.images
    }
    fn de_mut(b: &mut Board) -> &mut Vec<Self> {
        &mut b.images
    }
    fn edition(board: String, slot: Slot<Self>) -> Edit {
        Edit::Image { board, slot }
    }
    fn prendre_la_place_de(&mut self, autre: &Self) {
        (self.x, self.y) = (autre.x, autre.y);
        self.membrane_id.clone_from(&autre.membrane_id);
    }
}

impl Loge for CanvasFolder {
    fn de(b: &Board) -> &Vec<Self> {
        &b.folders
    }
    fn de_mut(b: &mut Board) -> &mut Vec<Self> {
        &mut b.folders
    }
    fn edition(board: String, slot: Slot<Self>) -> Edit {
        Edit::Folder { board, slot }
    }
    fn prendre_la_place_de(&mut self, autre: &Self) {
        (self.x, self.y) = (autre.x, autre.y);
    }
}

impl Loge for Annotation {
    fn de(b: &Board) -> &Vec<Self> {
        &b.annotations
    }
    fn de_mut(b: &mut Board) -> &mut Vec<Self> {
        &mut b.annotations
    }
    fn edition(board: String, slot: Slot<Self>) -> Edit {
        Edit::Annotation { board, slot }
    }
    /// Une flèche prend aussi ses bouts : un nœud d'un autre tableau n'en serait pas un.
    fn prendre_la_place_de(&mut self, autre: &Self) {
        self.set_membrane_id(autre.membrane_id().map(str::to_string));
        self.placer_depuis(autre, (0.0, 0.0));
        let bouts = |a: &Self| match a {
            Self::Arrow {
                source_id,
                target_id,
                source_block_id,
                target_block_id,
                source_text_sel,
                target_text_sel,
                ..
            } => Some((
                (source_id.clone(), target_id.clone()),
                (source_block_id.clone(), target_block_id.clone()),
                (source_text_sel.clone(), target_text_sel.clone()),
            )),
            _ => None,
        };
        let siens = bouts(autre);
        if let (
            Self::Arrow {
                source_id,
                target_id,
                source_block_id,
                target_block_id,
                source_text_sel,
                target_text_sel,
                ..
            },
            Some((noeuds, blocs, passages)),
        ) = (self, siens)
        {
            (*source_id, *target_id) = noeuds;
            (*source_block_id, *target_block_id) = blocs;
            (*source_text_sel, *target_text_sel) = passages;
        }
    }
}

#[cfg(test)]
#[path = "fusion_ailleurs_tests.rs"]
mod tests;
