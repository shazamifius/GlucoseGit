//! **Un nom ouvert meurt quand son propriétaire reprend le rideau, et un nom mort ne revient pas.**
//!
//! Une ouverture que la salle a sautée se renvoie, et peut passer après sa propre reprise ; une vieille lettre peut se redire.
//! Une reprise retire le tableau **en squelette** — son nom seul —, et c'est ce qui la distingue d'une suppression, qu'on peut
//! défaire.
//!
//! **Un rideau supprimé emporte ce qu'on y fait naître pendant ce temps** : un dossier, un rideau ouvert dans une de ses
//! membranes deviendraient, chez tous, un onglet que personne n'a créé. Celui-là, `Ctrl+Z` le rend.
//!
//! Les deux listes se déduisent des lettres, dans l'ordre de la salle : les mêmes pour tous.

use super::partage::{EditionPartagee, GestePartage, Nomme};
use super::reste_ici::{note_sans_ces_noms, squelette_de_tableau, tableau_sans_ces_noms, ATaire};
use super::{Edit, Slot};
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::store::rideau_ouvert::{fiches_de, ouverts_dits};
use crate::types::Annotation;
use std::collections::HashSet;

/// Les rideaux qui ne sont plus là, sous le nom qu'ils avaient ouverts.
#[derive(Debug, Clone, Default)]
pub struct NomsMorts {
    /// Repris par leur propriétaire : ce nom ne revient pas.
    repris: HashSet<String>,
    /// Supprimés avec leur membrane : qui les repose les rend.
    partis: HashSet<String>,
}

impl NomsMorts {
    /// Ce tableau est celui d'un rideau repris, ou en vient.
    fn est_mort(&self, nom: &str) -> bool {
        ouvert_dit(nom).is_some_and(|r| self.repris.contains(r) || self.partis.contains(r))
    }

    /// **Les morts, à la lecture de ce geste** : un rideau supprimé qu'il repose ne l'est plus ; celui qu'il ouvre dans un mort
    /// l'est.
    fn devant(&self, geste: &GestePartage) -> Self {
        let mut morts = self.clone();
        for pose in ouverts_dits(geste, true) {
            morts.partis.remove(pose);
        }
        loop {
            let avant = morts.partis.len();
            for pose in ouverts_dits(geste, true) {
                let dans_un_mort = |e| {
                    notes_posees(e).is_some_and(|(tableau, notes)| {
                        morts.est_mort(tableau) && notes.iter().any(|a| porte(a, pose))
                    })
                };
                if geste.editions.iter().any(dans_un_mort) {
                    morts.partis.insert(pose.to_string());
                }
            }
            if morts.partis.len() == avant {
                return morts;
            }
        }
    }

    /// Les noms que ce geste tue. Rend ceux que leur propriétaire reprend, et qui ne l'étaient pas.
    pub fn apprendre(&mut self, geste: &GestePartage) -> Vec<String> {
        self.partis = self.devant(geste).partis;
        self.partis
            .extend(ouverts_dits(geste, false).map(str::to_string));
        let mut neufs = Vec::new();
        for nom in geste.editions.iter().filter_map(tue) {
            if self.repris.insert(nom.to_string()) {
                neufs.push(nom.to_string());
            }
        }
        neufs
    }

    /// Pour ce tri, ce nom est mort lui aussi.
    pub(in crate::store) fn tenir_pour_mort(&mut self, nom: &str) {
        self.repris.insert(nom.to_string());
    }

    /// **Ce geste, sans ce qui nomme un mort.**
    pub fn trier(&self, geste: &GestePartage) -> GestePartage {
        let morts = self.devant(geste);
        let mort: ATaire = &|nom| morts.est_mort(nom);
        let vivantes = geste.editions.iter().filter_map(|e| match e {
            e if dans_quel_tableau(e).is_some_and(mort) => retrait_seul(e),
            EditionPartagee::Telle(edit) => {
                sans_reposer(edit.clone(), mort).map(EditionPartagee::Telle)
            }
            EditionPartagee::Deplacement(_) => Some(e.clone()),
        });
        GestePartage {
            editions: vivantes.collect(),
        }
    }

    /// **Ce geste, tel que la salle le lit** : sans les morts d'avant lui. Rend aussi les noms qu'il vient de tuer.
    pub fn lire(&mut self, geste: &GestePartage) -> (GestePartage, Vec<String>) {
        let vivant = self.trier(geste);
        (vivant, self.apprendre(geste))
    }
}

/// **Le retrait d'un mort, en squelette** : l'ouverture d'avant lui, refaite, a pu le reposer. Rien d'autre ne le touche.
fn retrait_seul(e: &EditionPartagee) -> Option<EditionPartagee> {
    let EditionPartagee::Telle(Edit::Board { slot }) = e else {
        return None;
    };
    let b = slot.before.as_deref().filter(|_| slot.after.is_none())?;
    let slot = Slot::removed(slot.index, squelette_de_tableau(b));
    Some(EditionPartagee::Telle(Edit::Board { slot }))
}

/// **Un mort ne se repose pas, mais se retire encore**. Rien si l'édition ne posait que cela.
fn sans_reposer(mut edit: Edit, mort: ATaire) -> Option<Edit> {
    match &mut edit {
        Edit::Folder { slot, .. } => {
            slot.after = slot.after.take().filter(|f| !mort(&f.child_board_id));
            (slot.before.is_some() || slot.after.is_some()).then_some(edit)
        }
        Edit::Annotation { slot, .. } => {
            let change = slot.before != slot.after;
            slot.after = (slot.after.take()).map(|a| Box::new(note_sans_ces_noms(*a, mort, false)));
            (!change || slot.before != slot.after).then_some(edit)
        }
        Edit::Board { slot } => {
            if let Some(b) = &mut slot.after {
                tableau_sans_ces_noms(b, mort, false);
            }
            Some(edit)
        }
        _ => Some(edit),
    }
}

/// Les notes que cette édition pose, et le tableau où elle les pose.
fn notes_posees(e: &EditionPartagee) -> Option<(&str, &[Annotation])> {
    match e {
        EditionPartagee::Telle(Edit::Annotation { board, slot }) => {
            Some((board, std::slice::from_ref(slot.after.as_deref()?)))
        }
        EditionPartagee::Telle(Edit::Board { slot }) => {
            (slot.after.as_deref()).map(|b| (b.id.as_str(), b.annotations.as_slice()))
        }
        _ => None,
    }
}

/// Ce rideau a sa fiche dans cette membrane.
fn porte(a: &Annotation, rideau: &str) -> bool {
    (fiches_de(a).iter()).any(|c| c.board_id.as_deref() == Some(rideau))
}

/// Le rideau que cette édition reprend.
fn tue(e: &EditionPartagee) -> Option<&str> {
    let EditionPartagee::Telle(Edit::Board { slot }) = e else {
        return None;
    };
    let b = slot.before.as_deref().filter(|_| slot.after.is_none())?;
    (ouvert_dit(&b.id) == Some(&b.id) && b.est_un_squelette()).then_some(b.id.as_str())
}

/// Le tableau que cette édition change, pose ou retire ; aucun si elle regarde tout le document.
pub(in crate::store) fn dans_quel_tableau(e: &EditionPartagee) -> Option<&str> {
    match e {
        EditionPartagee::Deplacement(d) => Some(&d.board),
        EditionPartagee::Telle(Edit::Board { slot }) => {
            (slot.after.as_deref().or(slot.before.as_deref())).map(|b| b.id.as_str())
        }
        EditionPartagee::Telle(edit) => edit.board_id(),
    }
}
