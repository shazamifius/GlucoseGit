//! **Un rideau ouvert ne s'écrit que depuis l'appareil qui l'a ouvert** (PARTAGE-4). Son nom dit lequel ; la lettre dit de quel
//! appareil elle vient.
//!
//! **Une seule règle, lue deux fois** : à la main qui fait, où le geste est refusé avant d'être vu ; à la lecture d'une lettre
//! ([`ecarter`]), où elle s'écarte entière, chez tous, au même numéro. Elle ne regarde que les éditions, jamais le document :
//! qui rejoue la salle plus tard écarte les mêmes.
//!
//! **Une exception** : un autre appareil du même propriétaire retire la membrane avec le rideau. Un appareil perdu n'en laisse
//! pas un que personne ne peut plus ôter. Le nom du propriétaire se choisit : cela garde d'une erreur, pas d'une malveillance.

use super::journal::partage::{EditionPartagee, GestePartage};
use super::journal::reste_ici::{note_sans_ces_noms, tableau_sans_ces_noms};
use super::journal::Edit;
use super::noms_de_tableaux::{est_un_rideau, ouvert_dit, ouvert_par, rideau_dit};
use super::rideau_ouvert::{fiches_de, Retenue};
use crate::types::{Annotation, CanvasFolder, MembraneCurtain};
use std::collections::HashSet;

/// Qui fait ce geste : son appareil, et le nom qu'il porte comme propriétaire de ses rideaux.
pub type DeQui<'a> = (&'a str, Option<&'a str>);

/// Ce qu'une édition touche.
#[derive(Clone, Copy)]
pub(super) enum Touche<'a> {
    Telle(&'a Edit),
    /// Un glisser, dans ce tableau.
    Deplacement(&'a str),
}

impl GestePartage {
    pub(super) fn touches(&self) -> impl Iterator<Item = Touche<'_>> + Clone {
        self.editions.iter().map(|e| match e {
            EditionPartagee::Telle(e) => Touche::Telle(e),
            EditionPartagee::Deplacement(d) => Touche::Deplacement(&d.board),
        })
    }
}

/// Pourquoi une lettre est écartée : le rideau d'un autre qu'elle touche, ou la règle qu'elle ne suit pas.
pub(super) enum Ecarte {
    Rideau(String),
    Regle(Retenue),
}

/// **Tous écarteraient-ils cette lettre ?** Qui la lit et qui l'envoie le demandent à ce seul juge.
pub(super) fn ecartee(geste: &GestePartage, de_qui: DeQui) -> Option<Ecarte> {
    let rideau = interdit(geste.touches(), de_qui, &|_| false);
    let rideau = rideau.map(|r| Ecarte::Rideau(r.to_string()));
    rideau.or_else(|| mal_range(geste.touches()).map(Ecarte::Regle))
}

/// **Cette lettre, ou rien** si elle touche au rideau qu'un autre appareil a ouvert.
pub fn ecarter(geste: GestePartage, de_qui: DeQui) -> GestePartage {
    match ecartee(&geste, de_qui) {
        None => geste,
        Some(_) => GestePartage::default(),
    }
}

/// **Un rideau ouvert ne contient que des nœuds, et sa membrane est à tous** : ni rideau ni dossier dedans, ni lui dans un
/// rideau. Ce qui s'ouvre, se reprend, se supprime ou revient est ainsi toujours un seul tableau. Rend ce qui retient ce geste.
pub(super) fn mal_range<'a>(mut touches: impl Iterator<Item = Touche<'a>>) -> Option<Retenue> {
    touches.find_map(|t| {
        let Touche::Telle(edit) = t else { return None };
        let ici = match edit {
            Edit::Board { slot } => slot.after.as_deref().map(|b| b.id.as_str()),
            e => e.board_id(),
        };
        let ici = ici.filter(|t| rideau_dit(t).is_some())?;
        let (_, fiches) = fiches_dites(edit);
        let ouvert = ouvert_dit(ici).is_some();
        let un_dossier = !est_un_rideau(ici) || !dossiers_dits(edit).1.is_empty();
        if ouvert && (un_dossier || fiches.iter().any(|c| c.board_id.is_some())) {
            return Some(Retenue::RienQueDesNoeuds);
        }
        let range = fiches.into_iter().any(|c| rideau_de(c).is_some());
        range.then_some(Retenue::OuvertDansUnRideau)
    })
}

/// **Ce que je dis, sans la fiche du rideau d'un autre appareil** : une membrane qui se repose entière la porterait, un tableau
/// retiré aussi, et la lettre serait écartée. Le rideau reste, et chacun lui rend sa porte (`journal/portes_ouvertes.rs`).
///
/// Un rideau que cette lettre retire garde sa fiche : c'est elle qui dit à qui il est.
pub(super) fn sans_ceux_des_autres(mut geste: GestePartage, appareil: &str) -> GestePartage {
    let retires: HashSet<String> = (geste.editions.iter())
        .filter_map(|e| match e {
            EditionPartagee::Telle(Edit::Board { slot }) if slot.after.is_none() => {
                slot.before.as_ref().map(|b| b.id.clone())
            }
            _ => None,
        })
        .collect();
    let d_un_autre = |nom: &str| ouvert_dit(nom).is_some_and(|r| !ouvert_par(r, appareil));
    let reste = |nom: &str| d_un_autre(nom) && !retires.contains(nom);
    for e in &mut geste.editions {
        match e {
            EditionPartagee::Telle(Edit::Annotation { slot, .. }) => {
                match (&mut slot.before, &mut slot.after) {
                    (None, Some(a)) => **a = note_sans_ces_noms((**a).clone(), &d_un_autre, false),
                    // Ôtée par `Ctrl+Z`, son rideau ouvert entre-temps : elle revient chez tous avec lui (🐞 392).
                    (Some(a), None) => **a = note_sans_ces_noms((**a).clone(), &reste, false),
                    _ => {}
                }
            }
            EditionPartagee::Telle(Edit::Board { slot }) => {
                match (&mut slot.before, &mut slot.after) {
                    (None, Some(b)) => tableau_sans_ces_noms(b, &d_un_autre, false),
                    (Some(b), None) => tableau_sans_ces_noms(b, &reste, false),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    geste
}

/// **Le rideau d'un autre appareil auquel ces éditions n'ont pas le droit de toucher** : elles y écrivent, posent ou changent sa
/// fiche, ouvrent un de ses tableaux par un dossier, ou le retirent. `repris` : ceux d'ici qui ne se lisent plus que, leur
/// reprise demandée.
pub(super) fn interdit<'a>(
    touches: impl Iterator<Item = Touche<'a>> + Clone,
    (appareil, nom): DeQui,
    repris: &dyn Fn(&str) -> bool,
) -> Option<&'a str> {
    let edits = touches.clone().filter_map(|t| match t {
        Touche::Telle(e) => Some(e),
        Touche::Deplacement(_) => None,
    });
    let otes: HashSet<&str> = (edits.flat_map(fiches_otees))
        .filter(|c| Some(&*c.owner_id) == nom)
        .filter_map(rideau_de)
        .filter(|r| !repris(r))
        .collect();
    let d_un_autre = |r: &&str| !ouvert_par(r, appareil) || repris(r);
    let mut touches = touches;
    touches.find_map(|t| {
        let (retire, ici) = match t {
            Touche::Deplacement(b) => return ouvert_dit(b).filter(d_un_autre),
            Touche::Telle(Edit::Board { slot }) => {
                let b = slot.after.as_deref().or(slot.before.as_deref());
                (slot.after.is_none(), b.map(|b| b.id.as_str()))
            }
            Touche::Telle(e) => (false, e.board_id()),
        };
        let Touche::Telle(edit) = t else { return None };
        let permis = |r: &&str| otes.contains(r);
        let y_ecrit = (ici.and_then(ouvert_dit)).filter(|r| !(retire && permis(r)));
        let ote = (fiches_otees(edit).into_iter().filter_map(rideau_de)).filter(|r| !permis(r));
        (y_ecrit.into_iter())
            .chain(ote)
            .chain(pose(edit))
            .find(d_un_autre)
    })
}

/// Le rideau ouvert dont c'est la fiche.
fn rideau_de(c: &MembraneCurtain) -> Option<&str> {
    c.board_id.as_deref().and_then(ouvert_dit)
}

/// Les fiches que cette édition ôte, sans les remettre.
fn fiches_otees(edit: &Edit) -> Vec<&MembraneCurtain> {
    let (avant, apres) = fiches_dites(edit);
    let reste = |c: &MembraneCurtain| apres.iter().any(|a| a.board_id == c.board_id);
    avant.into_iter().filter(|c| !reste(c)).collect()
}

/// Les rideaux ouverts dont cette édition pose ou change la fiche, ou qu'un dossier neuf ouvre.
fn pose(edit: &Edit) -> impl Iterator<Item = &str> {
    let (avant, apres) = fiches_dites(edit);
    let fiches = (apres.into_iter())
        .filter(move |c| !avant.iter().any(|a| pareilles(a, c)))
        .filter_map(rideau_de);
    let (avant, apres) = dossiers_dits(edit);
    let ouvre = |d: &&CanvasFolder| (d.id.clone(), d.child_board_id.clone());
    let deja: HashSet<_> = avant.iter().map(ouvre).collect();
    let dossiers = (apres.into_iter())
        .filter(move |d| !deja.contains(&ouvre(d)))
        .filter_map(|d| ouvert_dit(&d.child_board_id));
    fiches.chain(dossiers)
}

/// La même fiche, à la part de l'écran près : une version d'avant l'y écrit encore quand on tire le bord, et les lettres déjà
/// dans une salle aussi. Tous doivent écarter les mêmes.
fn pareilles(a: &MembraneCurtain, b: &MembraneCurtain) -> bool {
    let mut a = a.clone();
    a.collapsed_ratio = b.collapsed_ratio;
    a == *b
}

/// Les fiches de rideaux que dit cette édition, avant et après.
fn fiches_dites(edit: &Edit) -> (Vec<&MembraneCurtain>, Vec<&MembraneCurtain>) {
    fn notes<'a>(n: impl Iterator<Item = &'a Annotation>) -> Vec<&'a MembraneCurtain> {
        n.flat_map(fiches_de).collect()
    }
    match edit {
        Edit::Annotation { slot, .. } => (
            notes(slot.before.as_deref().into_iter()),
            notes(slot.after.as_deref().into_iter()),
        ),
        Edit::Board { slot } => (
            notes(slot.before.iter().flat_map(|b| &b.annotations)),
            notes(slot.after.iter().flat_map(|b| &b.annotations)),
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

/// Les dossiers que dit cette édition, avant et après.
fn dossiers_dits(edit: &Edit) -> (Vec<&CanvasFolder>, Vec<&CanvasFolder>) {
    match edit {
        Edit::Folder { slot, .. } => (
            slot.before.as_deref().into_iter().collect(),
            slot.after.as_deref().into_iter().collect(),
        ),
        Edit::Board { slot } => (
            slot.before.iter().flat_map(|b| &b.folders).collect(),
            slot.after.iter().flat_map(|b| &b.folders).collect(),
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

#[cfg(test)]
#[path = "interdit_tests.rs"]
mod tests;
