//! **Un état du passé, tel qu'il peut revenir aujourd'hui** : la Time Machine ramène ce que mon rideau contenait, jamais à qui il
//! était ouvert ; et rien de celui d'un autre.
//!
//! * Il était fermé, il est ouvert : il est repris, d'un geste à part, puis son contenu d'alors revient. Ce qui a été écrit
//!   fermé ne revient que fermé.
//! * Il était ouvert, il est fermé, ou n'est plus là : son contenu d'alors revient dans un rideau fermé.
//! * Ouvert depuis un autre appareil, il reste tel qu'aujourd'hui.

use super::noms_de_tableaux::{
    est_d_ici, ferme_de, ouvert_dit, ouvert_par, rideaux_dits, tel_que, vivant,
};
use super::rideau_ouvert::renomme_en;
use super::{Ouverture, Store};
use crate::types::Project;
use std::collections::BTreeSet;

impl Store {
    /// L'état `passe`, au nom et à l'ouverture que ses rideaux ont aujourd'hui.
    pub(super) fn le_passe_au_present(&mut self, mut passe: Project) -> Project {
        let alors: BTreeSet<String> = rideaux_dits(&passe).map(str::to_string).collect();
        for nom in alors.iter().filter(|n| est_d_ici(n)) {
            let la = vivant(&self.project, nom, &self.appareil).map(str::to_string);
            if let Some(ouvert) = la.filter(|la| !est_d_ici(la)) {
                self.ouvrir_mon_rideau(&ouvert, Ouverture::MoiSeul);
            }
        }
        let d_un_autre =
            |nom: &str| ouvert_dit(nom).is_some() && !ouvert_par(nom, &self.appareil);
        for nom in alors.iter().filter(|n| !d_un_autre(n)) {
            let neuf = match vivant(&self.project, nom, &self.appareil) {
                Some(la) => la.to_string(),
                None => ferme_de(nom).unwrap_or_else(|| nom.clone()),
            };
            renomme_en(&mut passe, nom, &neuf);
        }
        let aujourd_hui = rideaux_dits(&self.project).map(str::to_string);
        let mut autres = alors.clone();
        autres.extend(aujourd_hui);
        for nom in autres.iter().filter(|n| d_un_autre(n)) {
            tel_que(&mut passe, &self.project, nom);
        }
        passe
    }
}
