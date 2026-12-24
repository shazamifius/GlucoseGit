//! **Un nom ouvert meurt quand son propriétaire reprend le rideau, et un nom mort ne revient pas.**
//!
//! Rien d'autre n'empêchait un rideau repris de renaître : un `Ctrl+Z` d'un autre, un état restauré, une lettre redite. Une
//! reprise retire le tableau **en squelette** — son nom seul —, et c'est ce qui la distingue d'une suppression, qu'on peut
//! défaire. Le nom meurt avec tout ce qui le porte : un dossier né dedans, que le propriétaire n'a pas encore reçu.
//!
//! La liste ne fait que grandir et se déduit des lettres, dans l'ordre de la salle : la même pour tous.

use super::partage::{EditionPartagee, GestePartage, Nomme};
use super::reste_ici::{note_sans_ces_noms, tableau_sans_ces_noms, ATaire};
use super::{Edit, Slot};
use crate::store::noms_de_tableaux::ouvert_dit;
use crate::types::{Annotation, MembraneCurtain, Project};
use std::collections::HashSet;

/// Les rideaux repris, sous le nom qu'ils avaient ouverts.
#[derive(Debug, Clone, Default)]
pub struct NomsMorts(HashSet<String>);

impl NomsMorts {
    /// Ce tableau est celui d'un rideau repris, ou en vient.
    pub fn est_mort(&self, nom: &str) -> bool {
        ouvert_dit(nom).is_some_and(|rideau| self.0.contains(rideau))
    }

    /// Les noms que ce geste tue. Rend ceux qui ne l'étaient pas.
    pub fn apprendre(&mut self, geste: &GestePartage) -> Vec<String> {
        let mut neufs = Vec::new();
        for nom in geste.editions.iter().filter_map(tue) {
            if self.0.insert(nom.to_string()) {
                neufs.push(nom.to_string());
            }
        }
        neufs
    }

    /// **Ce geste, sans ce qui nomme un mort** ; et ce qu'il disait dans un rideau repris — un mot écrit avant de le savoir.
    pub fn trier(&self, geste: &GestePartage) -> (GestePartage, GestePartage) {
        let (mut vivant, tardif) = trier_par(geste, &|nom| self.est_mort(nom));
        self.oublier_les_reperes(&mut vivant);
        (vivant, tardif)
    }

    /// Le même geste, refait dans `projet` : un rideau repris y est encore tant que mes mots n'en sont pas partis.
    pub(in crate::store) fn a_refaire(
        &self,
        geste: &GestePartage,
        projet: &Project,
    ) -> GestePartage {
        let la = |r: &str| projet.boards.iter().any(|b| b.id == r);
        let mut a_refaire = trier_par(geste, &|nom| {
            self.est_mort(nom) && !ouvert_dit(nom).is_some_and(la)
        })
        .0;
        self.oublier_les_reperes(&mut a_refaire);
        a_refaire
    }

    /// La fiche d'un rideau repris, que ce geste ne change pas : elle n'est plus chez tous, et rien ne se range d'après elle.
    fn oublier_les_reperes(&self, geste: &mut GestePartage) {
        for e in &mut geste.editions {
            let EditionPartagee::Telle(Edit::Annotation { slot, .. }) = e else {
                continue;
            };
            let (Some(Annotation::Membrane { curtains: a, .. }), Some(z)) =
                (slot.before.as_deref_mut(), slot.after.as_deref_mut())
            else {
                continue;
            };
            let Annotation::Membrane { curtains: z, .. } = z else {
                continue;
            };
            let morte =
                |c: &&MembraneCurtain| c.board_id.as_deref().is_some_and(|t| self.est_mort(t));
            let inchangees: Vec<MembraneCurtain> = (a.iter().filter(morte))
                .filter(|c| z.contains(c))
                .cloned()
                .collect();
            a.retain(|c| !inchangees.contains(c));
            z.retain(|c| !inchangees.contains(c));
        }
    }

    /// **Ce geste, tel que la salle le lit** : sans les morts d'avant lui, et ceux qu'il tue emportent tout ce qui porte leur
    /// nom dans `projet`. Rend aussi ce qu'il disait dans un rideau repris, et les noms qu'il vient de tuer.
    pub fn lire(
        &mut self,
        geste: &GestePartage,
        projet: &Project,
    ) -> (GestePartage, GestePartage, Vec<String>) {
        let (mut vivant, tardif) = self.trier(geste);
        let neufs = self.apprendre(geste);
        let dits: HashSet<String> = (vivant.editions.iter())
            .filter_map(|e| dans_quel_tableau(e).map(str::to_string))
            .collect();
        for (i, b) in projet.boards.iter().enumerate() {
            let meurt = ouvert_dit(&b.id).is_some_and(|r| neufs.iter().any(|n| n == r));
            if meurt && !dits.contains(&b.id) {
                let slot = Slot::removed(i, super::reste_ici::squelette_de_tableau(b));
                (vivant.editions).push(EditionPartagee::Telle(Edit::Board { slot }));
            }
        }
        (vivant, tardif, neufs)
    }
}

/// Le geste sans ce qui nomme un tableau que `mort` dit repris, et ce qu'il y disait.
fn trier_par(geste: &GestePartage, mort: ATaire) -> (GestePartage, GestePartage) {
    let (mut vivant, mut tardif) = (GestePartage::default(), GestePartage::default());
    for e in &geste.editions {
        if dans_quel_tableau(e).is_some_and(|t| mort(t)) {
            tardif.editions.push(e.clone());
            continue;
        }
        let reste = match e {
            EditionPartagee::Telle(edit) => {
                sans_reposer(edit.clone(), mort).map(EditionPartagee::Telle)
            }
            EditionPartagee::Deplacement(_) => Some(e.clone()),
        };
        vivant.editions.extend(reste);
    }
    (vivant, tardif)
}

/// **Un mort ne se repose pas, mais se retire encore** : la fiche d'un rideau que deux appareils ont repris part avec le second
/// comme avec le premier. Rien si l'édition ne posait que cela.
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
