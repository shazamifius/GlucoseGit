//! **Qui a écrit, pour qui n'a qu'une membrane** (fiche 559) : « toi », « un humain », « une autre IA ».
//! Jamais un nom, jamais une date : ils diraient qui d'autre travaille ici, et quand.

use super::noms::Noms;
use super::ICI;
use crate::persist::histoire::Auteur;
use crate::store::journal::{signer_d_internet, Provenance, Provenances};
use std::collections::HashMap;

pub const TOI: &str = "toi";
/// L'utilisateur, ou un autre humain de ce canevas. Dire lequel dirait qu'il est partagé ; dire « l'utilisateur »
/// pour tous donnerait aux mots d'un invité l'autorité de celui à qui l'IA obéit.
pub const UN_HUMAIN: &str = "un humain";
pub const UNE_AUTRE: &str = "une autre IA";

/// Ce que `ecrits` dit des nœuds qu'elle voit, dans ces mots-là, sous leurs noms à elle.
pub(super) fn sans_noms(
    ecrits: Option<&HashMap<String, Provenance>>,
    noms: &Noms,
    signature: &str,
) -> Provenances {
    let moi = Auteur::d_un_agent(signature);
    let siens = (ecrits.into_iter().flatten())
        .filter(|(_, p)| p.retire.is_none())
        .filter_map(|(id, p)| Some((noms.vu(id)?.clone(), sans_nom(p, &moi))))
        .collect();
    let mut dits = Provenances::new();
    dits.insert(ICI.to_string(), siens);
    dits
}

fn sans_nom(p: &Provenance, moi: &Auteur) -> Provenance {
    let mut par: Vec<String> = Vec::new();
    for mots in &p.par {
        let auteur = (p.autres.iter().map(|(a, _)| a)).find(|a| a.en_mots().as_ref() == Some(mots));
        let dit = match auteur {
            Some(a) if a.id == moi.id => TOI,
            Some(a) if a.agent => UNE_AUTRE,
            _ => UN_HUMAIN,
        };
        if !par.iter().any(|d| d == dit) {
            par.push(dit.to_string());
        }
    }
    // Une autre IA d'internet reste une IA d'internet, sans dire laquelle.
    let d_internet = p.ecrit_d_internet(Some(moi));
    let autre = Auteur::d_un_agent(&signer_d_internet(UNE_AUTRE, "internet"));
    Provenance {
        par,
        le: 0,
        ne: None,
        autres: d_internet.then_some((autre, 0)).into_iter().collect(),
        retire: None,
    }
}
