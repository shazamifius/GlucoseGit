//! **PARTAGE-4 — à qui son rideau est ouvert** (« on peut définir […] que personne ne peut modifier à part lui sur son
//! rideau ») : à lui seul ; montré, et lui seul y écrit ; ou partagé, et chacun y écrit.
//!
//! **L'ouvrir ou le reprendre change son nom** (`noms_de_tableaux`), et sa fiche en prend un aussi. Ouvert, il part entier,
//! comme un tableau qui naît. Repris, son nom ouvert meurt chez tous (`journal/noms_morts`) et ce qu'il contient reste ici.

use super::journal::fusion_projet::fondre_le_document;
use super::journal::partage::{EditionPartagee, GestePartage};
use super::journal::Edit;
use super::noms_de_tableaux::{
    est_d_ici, noms_sous, oter, ouvert_dit, racine, renommer_partout, rideau_dit, rideau_seul,
    vivant, Neufs,
};
use super::Store;
use crate::types::{Annotation, CurtainEditable, CurtainVisibility, MembraneCurtain, Project};

/// **À qui un rideau est ouvert.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ouverture {
    /// Son propriétaire seul le voit.
    MoiSeul,
    /// Tous le voient, lui seul y écrit.
    Montre,
    /// Tous le voient et y écrivent.
    Partage,
}

impl Ouverture {
    /// Ce que dit la fiche d'un rideau.
    pub fn de(c: &MembraneCurtain) -> Self {
        match (c.visibility, c.editable) {
            (CurtainVisibility::Private, _) => Self::MoiSeul,
            (_, CurtainEditable::Owner) => Self::Montre,
            (_, CurtainEditable::Everyone) => Self::Partage,
        }
    }

    pub(super) fn en_fiche(self) -> (CurtainVisibility, CurtainEditable) {
        match self {
            Self::MoiSeul => (CurtainVisibility::Private, CurtainEditable::Owner),
            Self::Montre => (CurtainVisibility::Shared, CurtainEditable::Owner),
            Self::Partage => (CurtainVisibility::Shared, CurtainEditable::Everyone),
        }
    }
}

impl Store {
    /// La fiche du rideau de ce tableau.
    pub(super) fn fiche_du_rideau(&self, tableau: &str) -> Option<&MembraneCurtain> {
        fiches(&self.project).find(|c| c.board_id.as_deref() == Some(tableau))
    }

    /// **À qui mon rideau est ouvert** — `None` si ce tableau n'est pas celui d'un rideau, ou si ce rideau est à un
    /// autre : lui seul en décide.
    pub fn mon_rideau(&self, tableau: &str) -> Option<Ouverture> {
        let c = self.fiche_du_rideau(tableau)?;
        let a_moi = (self.proprietaire.as_deref()).is_none_or(|m| c.owner_id == m);
        a_moi.then(|| Ouverture::de(c))
    }

    /// **Ouvre mon rideau aux autres, ou le reprend**, en un geste que `Ctrl+Z` défait. Rend le nom que son tableau porte
    /// désormais ; `None` si rien ne change, s'il est à un autre, ou s'il s'ouvrirait loin de la salle, où personne ne le
    /// verrait. Le reprendre se peut toujours.
    pub fn ouvrir_mon_rideau(&mut self, tableau: &str, a_qui: Ouverture) -> Option<String> {
        let loin = self.partage.is_none() && a_qui != Ouverture::MoiSeul;
        if loin || self.lecteur() || self.journal.is_open() {
            return None;
        }
        let etait = self.mon_rideau(tableau).filter(|o| *o != a_qui)?;
        let (mut tableaux, mut fiches) = (Neufs::new(), Neufs::new());
        if (etait == Ouverture::MoiSeul) != (a_qui == Ouverture::MoiSeul) {
            tableaux = self.noms_de_l_autre_cote(tableau, a_qui != Ouverture::MoiSeul);
            let fiche = self.fiche_du_rideau(tableau)?.id.clone();
            let neuve = self.generate_id("curtain");
            fiches.insert(fiche, neuve);
        }
        let nom = (tableaux.get(tableau)).map_or_else(|| tableau.to_string(), String::clone);
        let avant = self.project.boards.iter().any(|b| b.id == nom);
        self.changer_d_un_bloc(|p| {
            renommer_partout(p, &tableaux, &fiches);
            for c in fiches_mut(p).filter(|c| c.board_id.as_deref() == Some(&*nom)) {
                (c.visibility, c.editable) = a_qui.en_fiche();
            }
        });
        // Un document abîmé ne se renomme pas : rien ne s'est ouvert.
        let fait = self.project.boards.iter().any(|b| b.id == nom);
        (fait || avant).then_some(nom)
    }

    /// **Un pas de ma pile qui ouvre ou reprend un rideau** le refait aujourd'hui, au lieu de rejouer celui d'hier : noms
    /// neufs, ce qu'il contient maintenant. Rend `None` si ce pas n'en est pas un ; sinon, s'il a fait quelque chose.
    pub(super) fn refaire_une_ouverture(&mut self, geste: &GestePartage) -> Option<bool> {
        let (racine, a_qui) = ouvre_ou_reprend(geste)?;
        let Some(la) = vivant(&self.project, &racine).map(str::to_string) else {
            return Some(false);
        };
        Some(self.ouvrir_mon_rideau(&la, a_qui).is_some())
    }

    /// **Mon rideau fermé cède sa racine** : un autre de mes appareils a rouvert le sien, et une racine n'est qu'à un rideau. Ce
    /// que j'ai écrit seul, ici, reste à moi, dans un rideau à part ; si je n'ai rien écrit, celui de `rouvert` suffit.
    pub(super) fn ceder_la_racine(&mut self, la_racine: &str, rouvert: &Project) {
        let d_ici = |id: &&str| est_d_ici(id) && rideau_dit(id) == Some(id);
        let Some(mien) = (self.project.boards.iter().map(|b| b.id.as_str()))
            .filter(d_ici)
            .find(|id| racine(id) == Some(la_racine))
            .map(str::to_string)
        else {
            return;
        };
        let le_leur = (rouvert.boards.iter())
            .find(|b| ouvert_dit(&b.id) == Some(&b.id) && racine(&b.id) == Some(la_racine));
        let pareil = le_leur.is_some_and(|b| {
            let leur = rideau_seul(&rouvert.boards, &b.id, &mien);
            let ici = rideau_seul(&self.project.boards, &mien, &mien);
            fondre_le_document(&leur, &ici, &leur).a_envoyer.is_empty()
        });
        let neuf = self.nommer_un_rideau();
        self.hors_de_la_pile(|s| {
            s.changer_d_un_bloc(|p| match pareil {
                true => oter(p, &mien),
                false => renommer_partout(p, &noms_sous(p, &mien, &neuf), &Neufs::new()),
            });
        });
    }
}

/// Les fiches de tous les rideaux d'un document.
pub(super) fn fiches(p: &Project) -> impl Iterator<Item = &MembraneCurtain> {
    (p.boards.iter().flat_map(|b| &b.annotations)).flat_map(|a| match a {
        Annotation::Membrane { curtains, .. } => curtains.as_slice(),
        _ => &[],
    })
}

pub(super) fn fiches_mut(p: &mut Project) -> impl Iterator<Item = &mut MembraneCurtain> {
    let notes = p.boards.iter_mut().flat_map(|b| &mut b.annotations);
    notes.flat_map(|a| match a {
        Annotation::Membrane { curtains, .. } => curtains.as_mut_slice(),
        _ => &mut [],
    })
}

/// Le rideau que ce geste fait passer d'un côté à l'autre, par sa racine, et à qui il l'ouvre.
fn ouvre_ou_reprend(geste: &GestePartage) -> Option<(String, Ouverture)> {
    let tableaux = |poses: bool| {
        geste.editions.iter().filter_map(move |e| match e {
            EditionPartagee::Telle(Edit::Board { slot }) => {
                let seul = slot.before.is_some() != slot.after.is_some();
                let b = if poses { &slot.after } else { &slot.before };
                b.as_deref()
                    .filter(|b| seul && rideau_dit(&b.id) == Some(&b.id))
            }
            _ => None,
        })
    };
    let (pose, r) = tableaux(true).find_map(|pose| {
        let r = racine(&pose.id)?;
        (tableaux(false))
            .any(|b| racine(&b.id) == Some(r) && est_d_ici(&b.id) != est_d_ici(&pose.id))
            .then_some((pose, r))
    })?;
    let a_qui = (geste.editions.iter())
        .filter_map(|e| match e {
            EditionPartagee::Telle(Edit::Annotation { slot, .. }) => slot.after.as_deref(),
            _ => None,
        })
        .flat_map(|a| match a {
            Annotation::Membrane { curtains, .. } => curtains.as_slice(),
            _ => &[],
        })
        .find(|c| c.board_id.as_deref() == Some(&pose.id))
        .map(Ouverture::de);
    let sinon = if est_d_ici(&pose.id) {
        Ouverture::MoiSeul
    } else {
        Ouverture::Montre
    };
    Some((r.to_string(), a_qui.unwrap_or(sinon)))
}

#[cfg(test)]
#[path = "rideau_ouvert_tests.rs"]
mod tests;
