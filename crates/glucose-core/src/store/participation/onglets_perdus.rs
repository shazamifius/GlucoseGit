//! **L'onglet où j'écrivais, supprimé par un autre** qui n'avait pas lu mes mots (🐞 412, fiche 611). Il ne revient pas tout seul : on
//! a pu vouloir le supprimer avec tout ce qu'il contient. Mais je l'apprends, et je sais où sont mes mots : la Time Machine les a.

use super::mes_mots::{mots, mots_de_la_case};
use super::Participation;
use crate::store::journal::partage::{EditionPartagee, GestePartage, Nomme};
use crate::store::journal::{Edit, Main};
use crate::store::noms_de_tableaux::rideau_dit;
use crate::types::{Board, Project};

/// Un onglet, ou un dossier, supprimé avec des mots à moi que l'autre n'avait pas lus.
#[derive(Debug, Clone, PartialEq)]
pub struct OngletPerdu {
    pub id: String,
    pub nom: String,
    pub dossier: bool,
    pub par: Main,
}

/// Les tableaux que ce geste supprime, tels que l'autre les voyait. Un rideau n'en est pas : seul celui qui l'a ouvert y écrit.
fn supprimes(geste: &GestePartage) -> Vec<&Board> {
    let tableaux = |pose: bool| {
        geste.editions.iter().filter_map(move |e| match e {
            EditionPartagee::Telle(Edit::Board { slot }) => match (&slot.before, &slot.after) {
                (None, Some(b)) if pose => Some(&**b),
                (Some(b), None) if !pose => Some(&**b),
                _ => None,
            },
            _ => None,
        })
    };
    let vraiment = |b: &&Board| {
        rideau_dit(&b.id).is_none()
            && !b.est_un_squelette()
            && !tableaux(true).any(|p| p.id == b.id)
    };
    tableaux(false).filter(vraiment).collect()
}

/// Ce geste supprime un tableau : ce que j'y avais écrit se lit juste avant lui, lettres d'avant comprises.
pub(super) fn en_supprime(geste: &GestePartage) -> bool {
    !supprimes(geste).is_empty()
}

/// Le tableau que celui-ci avait au-dessus de lui, et le nom du dossier qui l'ouvrait.
fn au_dessus<'a>(projet: &'a Project, id: &str) -> Option<(&'a Board, &'a str)> {
    projet.boards.iter().find_map(|b| {
        let d = b.folders.iter().find(|d| d.child_board_id == id)?;
        Some((b, d.name.as_str()))
    })
}

/// **Celui qu'on nomme** : le plus haut des tableaux supprimés ensemble au-dessus de celui-ci, et s'il était un dossier. Deux dossiers
/// croisés en route peuvent se contenir l'un l'autre : aucun n'est le plus haut, et tous nomment alors le même.
fn le_plus_haut<'a>(
    projet: &'a Project,
    partis: &[&'a Board],
    vu: &'a Board,
) -> (&'a str, &'a str, bool) {
    let mut montee = vec![(vu.id.as_str(), vu.name.as_str())];
    let (mut id, mut nom) = montee[0];
    while let Some((dessus, nom_du_dossier)) = au_dessus(projet, id) {
        if !partis.iter().any(|p| p.id == dessus.id) {
            return (id, nom_du_dossier, true);
        }
        if let Some(debut) = montee.iter().position(|m| m.0 == dessus.id) {
            (id, nom) = montee[debut..].iter().copied().min().unwrap_or((id, nom));
            break;
        }
        (id, nom) = (&dessus.id, &dessus.name);
        montee.push((id, nom));
    }
    (id, nom, false)
}

impl Participation {
    /// **Ce que ce geste d'un autre supprime avec des mots à moi**, avant qu'il ne s'applique : l'onglet ou le dossier qu'il a
    /// supprimé, une fois, même si j'écrivais plus bas.
    pub(super) fn perdre_des_onglets(
        &mut self,
        geste: &GestePartage,
        par: &Main,
        projet: &Project,
    ) {
        let partis = supprimes(geste);
        for vu in &partis {
            let ici = projet.boards.iter().find(|b| b.id == vu.id);
            if !ici.is_some_and(|ici| self.pas_lu(ici, vu)) {
                continue;
            }
            let (id, nom, dossier) = le_plus_haut(projet, &partis, vu);
            let perdu = OngletPerdu {
                id: id.to_string(),
                nom: nom.to_string(),
                dossier,
                par: par.clone(),
            };
            if !self.onglets_perdus.contains(&perdu) {
                self.onglets_perdus.push(perdu);
            }
        }
    }

    /// Des mots à moi sont dans ce tableau, et ne sont pas ceux qu'il y voyait.
    fn pas_lu(&self, ici: &Board, vu: &Board) -> bool {
        let ecrit = |m: &str| !m.trim().is_empty();
        let notes = ici.annotations.iter().any(|a| {
            self.mes_mots.sont_dans(a.id())
                && mots(a).is_some_and(|m| ecrit(&m))
                && mots(a) != vu.annotation(a.id()).and_then(mots)
        });
        notes
            || ici.panels.iter().any(|c| {
                let lue = vu.panels.iter().find(|v| v.id == c.id);
                let miens = mots_de_la_case(c);
                self.mes_mots.sont_dans(&c.id)
                    && ecrit(&miens)
                    && lue.map(mots_de_la_case) != Some(miens)
            })
    }
}

#[cfg(test)]
#[path = "onglets_perdus_tests.rs"]
mod tests;
