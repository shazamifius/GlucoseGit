//! **MEMB-1 — une membrane possède ce qu'on y dépose** (fiche 36, lot 4.2).
//!
//! # L'appartenance est écrite, pas redéduite
//!
//! Un élément garde ses vraies coordonnées ; ce qui dit qu'il appartient à une membrane est
//! son `membrane_id`. Le redéduire de la géométrie à chaque image serait faux dès qu'une
//! membrane minimisée rapetisse son contenu : elle le perdrait en le rangeant. La géométrie
//! ne fait donc que **proposer** — au dépôt d'un élément qu'on lâche, à la naissance d'un
//! élément qu'on pose —, et c'est [`crate::membrane_space::reconcile_membership`] qui juge :
//! la plus petite membrane qui contient le centre de l'élément tel qu'on le voit, jamais sa
//! propre descendance.
//!
//! # Ce qu'une membrane emporte
//!
//! Déplacer une membrane déplace ses membres, et les membres de ses membres. Glucose Tauri
//! laissait le contenu sur place — la moitié de ce que « posséder » veut dire. Supprimer une
//! membrane **libère** ses membres vers la membrane qui la contenait : le contenu ne se perd
//! jamais avec son cadre.
//!
//! Tout passe par le journal : annuler un dépôt rend la position **et** l'appartenance, en un
//! seul geste, et l'histoire du document les enregistre comme le reste.

use super::journal::{Edit, Slot};
use super::Store;
use crate::geometry::Rect;
use crate::membrane_reduite::{boite_dessinee, carte_des_reductions, naissance, Naissance};
use crate::membrane_space::{
    changements_sous_le_point, items_of_board, membrane_sous, reconcile_membership, resolve_items,
    resolve_items_figes, translations_au_depot, vrai_dans, MembershipChange, ResolveOptions,
};
use crate::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};

/// Ce qu'un déplacement emporte : la sélection, et le contenu des membranes qu'elle porte.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Emport {
    pub images: HashSet<String>,
    pub annotations: HashSet<String>,
}

impl Emport {
    /// La sélection, et tout ce que ses membranes possèdent — transitivement. Une appartenance
    /// en boucle (un document abîmé) ne fait pas tourner : un élément déjà emporté ne se
    /// revisite pas.
    pub fn de(board: &Board, images: &[String], annotations: &[String]) -> Self {
        let mut e = Self {
            images: images.iter().cloned().collect(),
            annotations: annotations.iter().cloned().collect(),
        };
        let mut a_vider: Vec<String> = board
            .annotations
            .iter()
            .filter(|a| est_une_membrane(a) && e.annotations.contains(a.id()))
            .map(|a| a.id().to_string())
            .collect();
        while let Some(m) = a_vider.pop() {
            for img in &board.images {
                if img.membrane_id.as_deref() == Some(m.as_str()) {
                    e.images.insert(img.id.clone());
                }
            }
            for a in &board.annotations {
                if a.membrane_id() == Some(m.as_str())
                    && e.annotations.insert(a.id().to_string())
                    && est_une_membrane(a)
                {
                    a_vider.push(a.id().to_string());
                }
            }
        }
        e
    }

    pub fn contient(&self, id: &str) -> bool {
        self.images.contains(id) || self.annotations.contains(id)
    }

    /// Les identifiants de tout ce qui est emporté.
    pub fn ids(&self) -> impl Iterator<Item = &String> {
        self.images.iter().chain(&self.annotations)
    }

    /// Les boîtes de ce qui est emporté, sur ce tableau : ce que l'aimantation demande. Une
    /// flèche n'a pas de boîte.
    pub fn boites(&self, board: &Board) -> Vec<Rect> {
        let images = board
            .images
            .iter()
            .filter(|i| self.images.contains(&i.id))
            .map(|i| i.rect());
        let annotations = board
            .annotations
            .iter()
            .filter(|a| self.annotations.contains(a.id()))
            .filter_map(Annotation::rect);
        images.chain(annotations).collect()
    }
}

pub(super) fn est_une_membrane(a: &Annotation) -> bool {
    matches!(a, Annotation::Membrane { .. })
}

/// **Comment un nœud neuf trouve sa membrane.**
#[derive(Debug, Clone, Copy)]
pub(super) enum Accueil<'a> {
    /// Il est posé là où l'on voit, entré ou non dans une membrane : la géométrie décide (MEMB-1).
    Vu(Option<&'a str>),
    /// Il dit déjà sa membrane, et sa place est celle du dedans : la géométrie n'en décide pas
    /// (MEMB-8). Pour ce qui raisonne à la place vraie — un groupe autour de ses nœuds, une IA qui
    /// nomme la membrane.
    Dit,
    /// Il prend la place d'un nœud de cette membrane : sa place est celle du dedans, comme la sienne.
    Chez(&'a str),
}

impl<'a> Accueil<'a> {
    /// L'accueil d'une pose de la main : chez celui qu'elle remplace, ou là où on la voit.
    pub(super) fn de(chez: Option<&'a str>, focus: Option<&'a str>) -> Self {
        chez.map_or(Accueil::Vu(focus), Accueil::Chez)
    }

    fn naissance(self, board: &Board, id: &str, vue: Option<Rect>) -> Option<Naissance> {
        match self {
            Accueil::Vu(focus) => naissance(board, focus, id, vue?),
            Accueil::Dit => None,
            Accueil::Chez(membrane) => Some(Naissance {
                membrane: membrane.to_string(),
                boite: vue?,
            }),
        }
    }

    /// **Une annotation naît là où on la voit** (🐞 341) : dans une minimisée, son coin reste sous
    /// la main et sa taille est la vraie, comme au dépôt — un texte garde ses lettres. Une membrane,
    /// elle, est le cadre qu'on a tracé : elle garde la boîte vue, pour entourer ce qu'on entoure.
    pub(super) fn annotation(self, board: &mut Board, index: usize) {
        let ann = &board.annotations[index];
        let Some(n) = self.naissance(board, ann.id(), ann.rect()) else {
            return;
        };
        let ann = &mut board.annotations[index];
        ann.set_membrane_id(Some(n.membrane));
        ann.translate(n.boite.left - ann.x(), n.boite.top - ann.y());
        if let Annotation::Membrane { width, height, .. } = ann {
            (*width, *height) = (n.boite.width, n.boite.height);
        }
    }

    /// La même, pour une photo : posée par son centre, c'est lui qui reste sous la main.
    pub(super) fn image(self, board: &mut Board, index: usize) {
        let img = &board.images[index];
        let Some(n) = self.naissance(board, &img.id, Some(img.rect())) else {
            return;
        };
        let centre = n.boite.center();
        let img = &mut board.images[index];
        img.membrane_id = Some(n.membrane);
        (img.x, img.y) = (centre.x, centre.y);
    }
}

impl Store {
    /// **MEMB-9 — une membrane qu'on trace prend ce qu'elle entoure** (fiche 134 § 12 ; demande
    /// du 23/11 au soir). Ses sœurs — les nœuds de la membrane qui la contient,
    /// ou libres comme elle — y passent quand **la loi du dépôt** les y range : la plus petite
    /// membrane qui contient leur centre ([`reconcile_membership`]). C'est l'appartenance qu'ils
    /// auraient si on les y lâchait, et celle du dossier tracé au même endroit (son emprise juge
    /// le centre) : une seule loi pour les trois gestes. Avant, l'outil ne prenait rien, et ses
    /// « Groupe » restaient vides — les déplacer laissait leur contenu derrière.
    ///
    /// Ce qu'une sœur membrane contient la suit sans changer d'appartenance ; aucune flèche ne
    /// bouge. Un geste ouvert garde tout : l'appelant fait de la pose et de l'adoption **un**
    /// geste.
    pub fn adopter_ce_qu_elle_entoure(&mut self, board_id: &str, membrane: &str) {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return;
        };
        let Some(parente) = b
            .annotations
            .iter()
            .find(|a| a.id() == membrane && est_une_membrane(a))
            .map(|a| a.membrane_id().map(str::to_string))
        else {
            return;
        };
        let soeurs: Vec<String> = b
            .images
            .iter()
            .filter(|i| i.membrane_id == parente)
            .map(|i| i.id.clone())
            .chain(
                b.annotations
                    .iter()
                    .filter(|a| a.id() != membrane && a.membrane_id() == parente.as_deref())
                    .map(|a| a.id().to_string()),
            )
            .collect();
        let items = items_of_board(b);
        let vus = resolve_items(&items, ResolveOptions::default());
        let mut adoptes: Vec<MembershipChange> = reconcile_membership(&items, &vus, &soeurs)
            .into_iter()
            .filter(|c| c.membrane_id.as_deref() == Some(membrane))
            .collect();
        // L'ordre des écritures ne doit rien au hasard d'un ensemble (le journal, l'histoire).
        adoptes.sort_by(|a, b| a.id.cmp(&b.id));
        self.poser_les_appartenances(board_id, &adoptes);
    }

    /// Ce que déplacer la sélection emporte sur ce tableau.
    pub fn ce_qu_emporte_la_selection(&self, board_id: &str) -> Emport {
        self.project
            .boards
            .iter()
            .find(|b| b.id == board_id)
            .map(|b| Emport::de(b, &self.selected_image_ids, &self.selected_annotation_ids))
            .unwrap_or_default()
    }

    /// **Le dépôt** : ce qu'on vient de lâcher appartient désormais à la plus petite membrane
    /// qui contient son centre — ou redevient libre. À appeler à la fin d'un geste qui a
    /// déplacé la sélection ; dans un geste encore ouvert, l'appartenance entre dans la même
    /// entrée d'annulation que le déplacement.
    pub fn rattacher_la_selection(&mut self, board_id: &str) {
        let deposes: Vec<String> = self
            .selected_image_ids
            .iter()
            .chain(&self.selected_annotation_ids)
            .cloned()
            .collect();
        self.deposer_la(board_id, deposes);
    }

    /// **Ces nœuds déposés là où ils sont** (MEMB-1) : chacun dans la membrane où il tombe.
    pub(crate) fn deposer_la(&mut self, board_id: &str, deposes: Vec<String>) -> bool {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return false;
        };
        let sans_membrane = !b.annotations.iter().any(est_une_membrane);
        let sans_appartenance = b
            .images
            .iter()
            .map(|i| i.membrane_id.as_deref())
            .chain(b.annotations.iter().map(Annotation::membrane_id))
            .all(|m| m.is_none());
        if deposes.is_empty() || (sans_membrane && sans_appartenance) {
            return false;
        }
        let items = items_of_board(b);
        let vus = resolve_items_figes(&items, ResolveOptions::default(), self.k_fige.as_ref());
        let mut changements = reconcile_membership(&items, &vus, &deposes);
        // L'ordre des écritures ne doit rien au hasard d'un ensemble : le journal, et
        // l'histoire qui le rejoue, restent les mêmes d'une exécution à l'autre.
        changements.sort_by(|a, b| a.id.cmp(&b.id));
        // Un nœud qui change d'échelle garde son centre vu (fiche 278) : sa place vraie suit.
        let deplacements = translations_au_depot(&items, &vus, &changements);
        self.poser_les_appartenances_et_places(board_id, &changements, &deplacements);
        !changements.is_empty()
    }

    /// **Fige les échelles** des minimisées là où elles sont : le contenu ne bouge plus sous la main
    /// tant qu'un nœud est en transit (`k_fige`, levé par [`Store::degeler_les_echelles`]).
    pub fn figer_les_echelles(&mut self, board_id: &str) {
        self.k_fige = self
            .project
            .boards
            .iter()
            .find(|b| b.id == board_id)
            .map(|b| {
                let items = items_of_board(b);
                resolve_items(&items, ResolveOptions::default())
                    .into_iter()
                    .filter_map(|(id, r)| Some((id, r.content_scale?)))
                    .collect()
            });
    }

    /// **Le dépôt de la sélection, décidé par le curseur** : toute la sélection entre dans la
    /// membrane qui contient `point` (vu), ou devient libre — un seul objet en transit, jamais
    /// deux destins. `true` si l'un d'eux a changé de membrane.
    pub fn deposer_la_selection_sous(&mut self, board_id: &str, point: (f64, f64)) -> bool {
        let tenus: Vec<String> = (self.selected_image_ids.iter())
            .chain(&self.selected_annotation_ids)
            .cloned()
            .collect();
        self.deposer_sous(board_id, &tenus, point)
    }

    /// Le même dépôt, pour ces nœuds.
    pub(super) fn deposer_sous(
        &mut self,
        board_id: &str,
        tenus: &[String],
        point: (f64, f64),
    ) -> bool {
        let Some(b) = self.project.boards.iter().find(|b| b.id == board_id) else {
            return false;
        };
        let items = items_of_board(b);
        let vus = resolve_items_figes(&items, ResolveOptions::default(), self.k_fige.as_ref());
        let mut changements = changements_sous_le_point(&items, &vus, tenus, point);
        changements.sort_by(|a, b| a.id.cmp(&b.id));
        let deplacements = translations_au_depot(&items, &vus, &changements);
        self.poser_les_appartenances_et_places(board_id, &changements, &deplacements);
        !changements.is_empty()
    }

    /// **La membrane qui reçoit ce point du tableau**, et le coin de sa boîte ; aucune si le point est libre.
    pub fn membrane_sous_le_point(
        &self,
        board_id: &str,
        point: (f64, f64),
    ) -> Option<(String, (f64, f64))> {
        let b = self.board(board_id)?;
        if !b.annotations.iter().any(est_une_membrane) {
            return None;
        }
        let items = items_of_board(b);
        let vus = resolve_items(&items, ResolveOptions::default());
        let id = membrane_sous(&items, &vus, point, |_| true)?;
        let coin = self.coin_de_la_membrane(board_id, &id)?;
        Some((id, coin))
    }

    /// **La place vraie, dans cette membrane, de ce qui s'y voit en `point`** : dans une minimisée, celle du dedans.
    pub(super) fn dans_la_membrane(
        &self,
        board_id: &str,
        membrane: &str,
        point: (f64, f64),
    ) -> Option<(f64, f64)> {
        let items = items_of_board(self.board(board_id)?);
        let vus = resolve_items_figes(&items, ResolveOptions::default(), self.k_fige.as_ref());
        let m = items.iter().find(|i| i.id == membrane)?;
        vrai_dans(m, vus.get(membrane)?, point)
    }

    /// **Ce qui se pose désormais prend la place d'un nœud de cette membrane** (🐞 341) : sa place est
    /// celle du dedans, et ne se convertit pas ; si elle n'est plus là, il naît où on le voit. Rend
    /// celle d'avant, à remettre une fois posé.
    pub fn poser_chez(&mut self, membrane: Option<String>) -> Option<String> {
        std::mem::replace(&mut self.chez, membrane)
    }

    /// La membrane dite par [`Self::poser_chez`], si ce tableau la porte encore.
    pub fn chez_encore_la(&self, board_id: &str) -> Option<String> {
        let m = self.chez.as_ref()?;
        let a = self.project.annotation(board_id, m)?;
        est_une_membrane(a).then(|| m.clone())
    }

    /// **La boîte de ce nœud là où on la voit** : réduite, si une minimisée le porte.
    pub fn boite_vue(&self, board_id: &str, id: &str) -> Option<Rect> {
        let b = self.board(board_id)?;
        let annotation = self.project.annotation(board_id, id);
        let r = match annotation {
            Some(a) => a.rect()?,
            None => self.image(board_id, id)?.rect(),
        };
        let carte = carte_des_reductions(b, self.focus.as_deref());
        Some(boite_dessinee(carte.as_ref(), id, r))
    }

    /// **À quelle échelle se verra un nœud posé en `vue`** de ce tableau : celle de la minimisée où
    /// il naîtrait, 1 ailleurs. Rien à calculer sans minimisée.
    pub fn echelle_de_naissance(&self, vue: Rect) -> f64 {
        let nee = (self.active_board())
            .and_then(|b| naissance(b, self.focus.as_deref(), "", vue))
            .filter(|n| n.boite.width > 0.0);
        nee.map_or(1.0, |n| vue.width / n.boite.width)
    }

    /// **Le coin de cette membrane** ; rien si ce tableau ne la porte plus.
    pub fn coin_de_la_membrane(&self, board_id: &str, id: &str) -> Option<(f64, f64)> {
        let mut membranes =
            (self.board(board_id)?.annotations.iter()).filter(|a| est_une_membrane(a));
        let boite = membranes.find(|a| a.id() == id)?.rect()?;
        Some((boite.left, boite.top))
    }

    /// Les échelles se recalculent de nouveau, avec le nœud lâché dans leur étendue.
    pub fn degeler_les_echelles(&mut self) {
        self.k_fige = None;
    }

    /// Écrit ces appartenances, par le journal. Aucune flèche ne bouge : seule l'appartenance
    /// change.
    pub(super) fn poser_les_appartenances(
        &mut self,
        board_id: &str,
        changements: &[MembershipChange],
    ) {
        self.poser_les_appartenances_et_places(board_id, changements, &[]);
    }

    /// Les mêmes appartenances, et ces places vraies décalées `(id, dx, dy)` — **un seul geste**,
    /// donc un seul `Ctrl+Z` qui rend l'appartenance et la place.
    pub(super) fn poser_les_appartenances_et_places(
        &mut self,
        board_id: &str,
        changements: &[MembershipChange],
        deplacements: &[(String, f64, f64)],
    ) {
        let Some(b) = self.project.boards.iter_mut().find(|b| b.id == board_id) else {
            return;
        };
        let mut edits = Vec::new();
        for c in changements {
            if let Some(i) = b.images.iter().position(|x| x.id == c.id) {
                let avant = b.images[i].clone();
                b.images[i].membrane_id = c.membrane_id.clone();
                edits.push(Edit::Image {
                    board: board_id.to_string(),
                    slot: Slot::changed(i, avant, b.images[i].clone()),
                });
            } else if let Some(i) = b.annotations.iter().position(|a| a.id() == c.id) {
                let avant = b.annotations[i].clone();
                b.annotations[i].set_membrane_id(c.membrane_id.clone());
                edits.push(Edit::Annotation {
                    board: board_id.to_string(),
                    slot: Slot::changed(i, avant, b.annotations[i].clone()),
                });
            }
        }
        for (id, dx, dy) in deplacements {
            if let Some(i) = b.images.iter().position(|x| &x.id == id) {
                let avant = b.images[i].clone();
                b.images[i].x += dx;
                b.images[i].y += dy;
                edits.push(Edit::Image {
                    board: board_id.to_string(),
                    slot: Slot::changed(i, avant, b.images[i].clone()),
                });
            } else if let Some(i) = b.annotations.iter().position(|a| a.id() == id) {
                let avant = b.annotations[i].clone();
                b.annotations[i].translate(*dx, *dy);
                edits.push(Edit::Annotation {
                    board: board_id.to_string(),
                    slot: Slot::changed(i, avant, b.annotations[i].clone()),
                });
            }
        }
        self.record_as_one_gesture(edits);
    }
}

/// Les membres des membranes `partantes` passent à la membrane qui les contenait — la
/// première de leurs ascendantes qui reste. Rend les écritures, à faire **avant** celles qui
/// retirent les membranes : leurs index sont encore ceux du tableau entier.
pub(super) fn liberer_les_membres(board: &mut Board, partantes: &HashSet<&str>) -> Vec<Edit> {
    let parent: HashMap<String, Option<String>> = board
        .annotations
        .iter()
        .filter(|a| est_une_membrane(a) && partantes.contains(a.id()))
        .map(|a| (a.id().to_string(), a.membrane_id().map(str::to_string)))
        .collect();
    if parent.is_empty() {
        return Vec::new();
    }
    let heritiere = |depart: &str| -> Option<String> {
        let mut vus = HashSet::new();
        let mut m = parent.get(depart).cloned().flatten();
        while let Some(courante) = m.clone() {
            if !parent.contains_key(&courante) || !vus.insert(courante.clone()) {
                break;
            }
            m = parent.get(&courante).cloned().flatten();
        }
        m.filter(|x| !parent.contains_key(x))
    };
    let mut edits = Vec::new();
    for (i, img) in board.images.iter_mut().enumerate() {
        let Some(m) = img.membrane_id.clone().filter(|m| parent.contains_key(m)) else {
            continue;
        };
        let avant = img.clone();
        img.membrane_id = heritiere(&m);
        edits.push(Edit::Image {
            board: board.id.clone(),
            slot: Slot::changed(i, avant, img.clone()),
        });
    }
    for (i, a) in board.annotations.iter_mut().enumerate() {
        if partantes.contains(a.id()) {
            continue;
        }
        let Some(m) = a
            .membrane_id()
            .map(str::to_string)
            .filter(|m| parent.contains_key(m))
        else {
            continue;
        };
        let avant = a.clone();
        a.set_membrane_id(heritiere(&m));
        edits.push(Edit::Annotation {
            board: board.id.clone(),
            slot: Slot::changed(i, avant, a.clone()),
        });
    }
    edits
}

#[cfg(test)]
#[path = "membranes_342_tests.rs"]
mod tests_342;

#[cfg(test)]
#[path = "membranes_tests.rs"]
mod tests;
