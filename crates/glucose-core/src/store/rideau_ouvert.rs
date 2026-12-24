//! **PARTAGE-4 — à qui son rideau est ouvert** : à lui seul, ou à tous ceux du canevas, qui le lisent. Lui seul y écrit, depuis
//! l'appareil où il l'a ouvert (« on peut définir […] que personne ne peut modifier à part lui sur son rideau »).
//!
//! **L'ouvrir ou le reprendre change son nom** (`noms_de_tableaux`), et sa fiche avec. Ouvert, il part entier, comme un tableau
//! qui naît. Repris, son nom ouvert meurt chez tous (`journal/noms_morts`) et ce qu'il contient reste ici.

use super::journal::partage::{EditionPartagee, GestePartage};
use super::journal::Edit;
use super::noms_de_tableaux::{
    est_d_ici, est_un_rideau, noms_sous, ouvert_de, ouvert_dit, ouvert_par, racine,
    renommer_partout, vivant, Neufs,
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
}

impl Ouverture {
    /// Ce que dit la fiche d'un rideau.
    pub fn de(c: &MembraneCurtain) -> Self {
        match c.visibility {
            CurtainVisibility::Private => Self::MoiSeul,
            CurtainVisibility::Shared => Self::Montre,
        }
    }

    pub(super) fn en_fiche(self) -> (CurtainVisibility, CurtainEditable) {
        let qui_le_voit = match self {
            Self::MoiSeul => CurtainVisibility::Private,
            Self::Montre => CurtainVisibility::Shared,
        };
        (qui_le_voit, CurtainEditable::Owner)
    }
}

/// **Ce qui retient un rideau de s'ouvrir** : l'interface le dit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retenue {
    /// Loin de la salle, ou entré par un code qui ne fait que regarder.
    LoinDeLaSalle,
    /// Cet appareil n'a pas pu garder sa marque.
    SansMarque,
    /// Sa membrane est dans un rideau fermé, ou n'est plus là : personne n'en verrait la porte.
    SansPorte,
    /// Quelqu'un de présent a un Glucose qui ne connaît pas cette règle : il y écrirait, et garderait le rideau après la reprise.
    TropAncien,
    /// La salle n'a pas encore reçu sa reprise.
    RepriseEnRoute,
}

/// Ce qu'est devenu un pas de ma pile qui ouvrait ou reprenait un rideau.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PasDOuverture {
    Fait,
    Rien,
    /// Il ne peut pas encore se rouvrir : le pas attend dans la pile.
    TropTot,
}

impl Store {
    /// La fiche du rideau de ce tableau.
    pub(super) fn fiche_du_rideau(&self, tableau: &str) -> Option<&MembraneCurtain> {
        fiches(&self.project).find(|c| c.board_id.as_deref() == Some(tableau))
    }

    /// **À qui mon rideau est ouvert** — `None` si ce tableau n'est pas celui d'un rideau, ou si un autre appareil l'a ouvert :
    /// lui seul en décide. Son nom le dit ; la fiche, pour un rideau d'avant les noms.
    pub fn mon_rideau(&self, tableau: &str) -> Option<Ouverture> {
        let c = self.fiche_du_rideau(tableau)?;
        if est_un_rideau(tableau) {
            return match est_d_ici(tableau) {
                true => Some(Ouverture::MoiSeul),
                false => ouvert_par(tableau, &self.appareil).then_some(Ouverture::Montre),
            };
        }
        let a_moi = (self.proprietaire.as_deref()).is_none_or(|m| c.owner_id == m);
        a_moi.then(|| Ouverture::de(c))
    }

    /// **Ouvre mon rideau aux autres, ou le reprend**, en un geste que `Ctrl+Z` défait. Rend le nom que son tableau porte
    /// désormais ; `None` si rien ne change, s'il n'est pas à moi, ou si quelque chose le retient de s'ouvrir
    /// ([`Store::ce_qui_le_retient`]). Le reprendre se peut toujours : les rideaux que j'avais ouverts dedans se ferment avec lui.
    pub fn ouvrir_mon_rideau(&mut self, tableau: &str, a_qui: Ouverture) -> Option<String> {
        if self.lecteur() || self.journal.is_open() {
            return None;
        }
        // Ce qui s'est fait sous l'ancien nom part sous l'ancien nom : ouvert puis repris avant tout envoi, le rideau partait sans
        // son tableau, et la porte retirée par un autre ne revenait que chez moi.
        self.partager_les_gestes();
        self.mon_rideau(tableau).filter(|o| *o != a_qui)?;
        let neufs = match a_qui {
            Ouverture::MoiSeul => self.noms_a_changer(Some(tableau)),
            Ouverture::Montre if self.ce_qui_le_retient(tableau).is_some() => return None,
            Ouverture::Montre => {
                let nom = self.nom_ouvert(tableau)?;
                noms_sous(&self.project, tableau, &nom)
            }
        };
        let nom = neufs.get(tableau)?.clone();
        self.changer_les_noms(&neufs);
        // Un document abîmé ne se renomme pas : rien ne s'est ouvert.
        self.project
            .boards
            .iter()
            .any(|b| b.id == nom)
            .then_some(nom)
    }

    /// Combien d'éléments ce rideau contient, avec ceux des tableaux qu'on ouvre depuis lui : ce qui partirait en l'ouvrant.
    pub fn elements_du_rideau(&self, tableau: &str) -> usize {
        let siens = noms_sous(&self.project, tableau, tableau);
        (self.project.boards.iter())
            .filter(|b| b.id == tableau || siens.contains_key(&b.id))
            .map(|b| b.annotations.len() + b.images.len() + b.folders.len())
            .sum()
    }

    /// **Pourquoi ce rideau fermé ne peut pas s'ouvrir maintenant** ; rien ne le retient sinon.
    ///
    /// Rouvert avant que la salle n'ait numéroté sa reprise, il aurait deux noms ouverts à la fois pour qui revient.
    pub fn ce_qui_le_retient(&self, tableau: &str) -> Option<Retenue> {
        let Some(p) = self.partage.as_ref().filter(|p| p.ecrivain) else {
            return Some(Retenue::LoinDeLaSalle);
        };
        if self.appareil.is_empty() {
            return Some(Retenue::SansMarque);
        }
        if p.sans_la_regle {
            return Some(Retenue::TropAncien);
        }
        let ici = super::journal::reste_ici::tableaux_d_ici(&self.project, None);
        let porte = (self.membrane_du_rideau(tableau))
            .filter(|(la, _)| !est_d_ici(la) && !ici.contains(*la));
        if porte.is_none() {
            return Some(Retenue::SansPorte);
        }
        ouvert_de(tableau)
            .filter(|o| p.dit_encore(o))
            .map(|_| Retenue::RepriseEnRoute)
    }

    /// **Un pas de ma pile qui ouvre ou reprend un rideau** le refait aujourd'hui, au lieu de rejouer celui d'hier : nom neuf, ce
    /// qu'il contient maintenant. `None` si ce pas n'en est pas un.
    pub(super) fn refaire_une_ouverture(&mut self, geste: &GestePartage) -> Option<PasDOuverture> {
        let (nom, a_qui) = ouvre_ou_reprend(geste)?;
        let Some(la) = vivant(&self.project, &nom, &self.appareil).map(str::to_string) else {
            return Some(PasDOuverture::Rien);
        };
        let ferme = self.mon_rideau(&la) == Some(Ouverture::MoiSeul);
        if a_qui == Ouverture::Montre && ferme {
            self.rideau_retenu = self.ce_qui_le_retient(&la);
            let attend = matches!(
                self.rideau_retenu,
                Some(Retenue::LoinDeLaSalle | Retenue::TropAncien | Retenue::RepriseEnRoute)
            );
            if attend {
                return Some(PasDOuverture::TropTot);
            }
        }
        Some(match self.ouvrir_mon_rideau(&la, a_qui) {
            Some(_) => PasDOuverture::Fait,
            None => PasDOuverture::Rien,
        })
    }

    /// Ces rideaux que j'avais ouverts se ferment ici, hors de ma pile : la salle ne les a plus, ou va les perdre.
    pub(super) fn refermer(&mut self, ouverts: &[String]) {
        for nom in ouverts {
            self.hors_de_la_pile(|s| {
                if s.ouvrir_mon_rideau(nom, Ouverture::MoiSeul).is_some() {
                    s.rideaux_refermes += 1;
                }
            });
        }
    }
}

/// Les fiches de tous les rideaux d'un document.
pub(super) fn fiches(p: &Project) -> impl Iterator<Item = &MembraneCurtain> {
    (p.boards.iter().flat_map(|b| &b.annotations)).flat_map(fiches_de)
}

/// Celles que porte une note.
pub(super) fn fiches_de(a: &Annotation) -> &[MembraneCurtain] {
    match a {
        Annotation::Membrane { curtains, .. } => curtains,
        _ => &[],
    }
}

/// Les rideaux ouverts que ce geste pose (`poses`), ou retire.
pub(super) fn ouverts_dits(geste: &GestePartage, poses: bool) -> impl Iterator<Item = &str> {
    rideaux_changes(geste, poses).filter(|r| ouvert_dit(r).is_some())
}

/// Les rideaux dont ce geste pose le tableau, ou le retire.
fn rideaux_changes(geste: &GestePartage, poses: bool) -> impl Iterator<Item = &str> {
    geste.editions.iter().filter_map(move |e| match e {
        EditionPartagee::Telle(Edit::Board { slot }) => {
            let seul = slot.before.is_some() != slot.after.is_some();
            let b = if poses { &slot.after } else { &slot.before };
            (b.as_deref().filter(|_| seul))
                .map(|b| b.id.as_str())
                .filter(|id| est_un_rideau(id))
        }
        _ => None,
    })
}

/// Le rideau que ce geste fait passer d'un côté à l'autre, sous son nom neuf, et à qui il l'ouvre. Ceux qui se ferment avec lui
/// ont leur fiche dans un tableau que le geste pose ; la sienne est dans une membrane qui ne bouge pas.
fn ouvre_ou_reprend(geste: &GestePartage) -> Option<(String, Ouverture)> {
    let en_place = |nom: &str| {
        geste.editions.iter().any(|e| match e {
            EditionPartagee::Telle(Edit::Annotation { slot, .. }) => (slot.after.as_deref())
                .is_some_and(|a| {
                    fiches_de(a)
                        .iter()
                        .any(|c| c.board_id.as_deref() == Some(nom))
                }),
            _ => false,
        })
    };
    let pose = rideaux_changes(geste, true).find(|pose| {
        let autre_cote = |b: &str| racine(b) == racine(pose) && est_d_ici(b) != est_d_ici(pose);
        rideaux_changes(geste, false).any(autre_cote) && en_place(pose)
    })?;
    let a_qui = match est_d_ici(pose) {
        true => Ouverture::MoiSeul,
        false => Ouverture::Montre,
    };
    Some((pose.to_string(), a_qui))
}

/// Ces tableaux sous leur nom neuf : la Time Machine ramène un rideau sous celui d'aujourd'hui.
pub(super) fn renomme_en(passe: &mut Project, nom: &str, neuf: &str) {
    let neufs: Neufs = noms_sous(passe, nom, neuf);
    renommer_partout(passe, &neufs);
}
