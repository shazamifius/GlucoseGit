//! **Un état du passé, tel qu'il peut revenir aujourd'hui** : la Time Machine ramène ce qu'un rideau contenait, jamais à qui il
//! était ouvert.
//!
//! * Il était fermé, il est ouvert : il est repris, d'un geste à part, puis son contenu d'alors revient. Ce qui a été écrit
//!   fermé ne revient que fermé.
//! * Il était ouvert, il est fermé : son contenu d'alors revient dans le rideau fermé.
//! * Il a été repris, et n'est plus ici : le mien revient fermé, celui d'un autre ne revient pas.

use super::journal::reste_ici::tableau_sans_ces_noms;
use super::noms_de_tableaux::{
    est_d_ici, ouvert_dit, racine, renommer_partout, rideau_dit, vivant, Neufs,
};
use super::rideau_ouvert::{fiches, fiches_mut};
use super::{Ouverture, Store};
use crate::types::{CurtainEditable, CurtainVisibility, MembraneCurtain, Project};

/// Ce que devient un rideau du passé.
enum Sort {
    /// Il est là, sous ce nom : son contenu y revient.
    Vivant(String),
    /// Il revient à côté, à moi seul.
    APart,
    /// Son propriétaire l'a repris : il ne revient pas.
    Repris,
    /// Tel quel : supprimé depuis, ou jamais ouvert.
    Tel,
}

impl Store {
    /// L'état `passe`, au nom et à l'ouverture que ses rideaux ont aujourd'hui.
    pub(super) fn le_passe_au_present(&mut self, mut passe: Project) -> Project {
        let rideaux: Vec<String> = (passe.boards.iter().map(|b| &b.id))
            .filter(|id| rideau_dit(id) == Some(id))
            .cloned()
            .collect();
        for nom in rideaux {
            match self.sort_de(&nom, &passe) {
                Sort::Vivant(la) => self.revenir_sous(&mut passe, &nom, &la),
                Sort::APart => {
                    let neuf = self.nommer_un_rideau();
                    let fiche = self.generate_id("curtain");
                    let seul = Ouverture::MoiSeul.en_fiche();
                    renommer_le_rideau(&mut passe, &nom, &neuf, Some((&fiche, seul)));
                }
                Sort::Repris => {
                    let sien = |id: &str| rideau_dit(id) == Some(&nom);
                    passe.boards.retain(|b| !sien(&b.id));
                    for b in &mut passe.boards {
                        tableau_sans_ces_noms(b, &sien, false);
                    }
                }
                Sort::Tel => {}
            }
        }
        passe
    }

    fn sort_de(&mut self, nom: &str, passe: &Project) -> Sort {
        let la = racine(nom).and_then(|r| vivant(&self.project, r).map(str::to_string));
        if let Some(la) = la {
            if est_d_ici(&la) || !est_d_ici(nom) {
                return Sort::Vivant(la);
            }
            let repris = self.ouvrir_mon_rideau(&la, Ouverture::MoiSeul);
            return repris.map_or(Sort::APart, Sort::Vivant);
        }
        let mort = (self.partage.as_ref()).is_some_and(|p| p.morts.est_mort(nom));
        if ouvert_dit(nom).is_none() || !mort {
            return Sort::Tel;
        }
        let fiche = fiches(passe).find(|c| c.board_id.as_deref() == Some(nom));
        let a_moi = |c: &MembraneCurtain| Some(&c.owner_id) == self.proprietaire.as_ref();
        match fiche.is_some_and(a_moi) {
            true => Sort::APart,
            false => Sort::Repris,
        }
    }

    /// Le rideau `nom` de ce passé prend le nom de celui d'aujourd'hui, et sa fiche.
    fn revenir_sous(&self, passe: &mut Project, nom: &str, la: &str) {
        let fiche = (self.fiche_du_rideau(la)).map(|c| (&*c.id, (c.visibility, c.editable)));
        renommer_le_rideau(passe, nom, la, fiche);
    }
}

fn renommer_le_rideau(
    p: &mut Project,
    nom: &str,
    neuf: &str,
    fiche: Option<(&str, (CurtainVisibility, CurtainEditable))>,
) {
    let tableaux: Neufs = (p.boards.iter().map(|b| &b.id))
        .filter(|id| rideau_dit(id) == Some(nom))
        .map(|id| (id.clone(), format!("{neuf}{}", &id[nom.len()..])))
        .collect();
    renommer_partout(p, &tableaux, &Neufs::new());
    let Some((id, a_qui)) = fiche else {
        return;
    };
    for c in fiches_mut(p).filter(|c| c.board_id.as_deref() == Some(neuf)) {
        id.clone_into(&mut c.id);
        (c.visibility, c.editable) = a_qui;
    }
}
