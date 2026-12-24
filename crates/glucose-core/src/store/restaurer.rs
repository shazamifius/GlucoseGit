//! **Un état du passé, tel qu'il peut revenir aujourd'hui** : la Time Machine ramène ce que mon rideau contenait, jamais à qui il
//! était ouvert ; et rien de celui d'un autre.
//!
//! * Il était fermé, il est ouvert : il reste tel qu'aujourd'hui. Ce qui a été écrit fermé ne revient que fermé.
//! * Il était ouvert, il est fermé, ou n'est plus là : son contenu d'alors revient dans un rideau fermé.
//! * Ouvert depuis un autre appareil, ou sa reprise demandée, il reste tel qu'aujourd'hui.

use super::noms_de_tableaux::{
    est_d_ici, ferme_de, ouvert_dit, ouvert_par, rideaux_dits, tel_que, vivant,
};
use super::rideau_ouvert::{fiches, renomme_en};
use super::Store;
use crate::types::Project;
use std::collections::BTreeSet;

impl Store {
    /// L'état `passe`, au nom et à l'ouverture que ses rideaux ont aujourd'hui.
    pub(super) fn le_passe_au_present(&self, mut passe: Project) -> Project {
        let alors: BTreeSet<String> = rideaux_dits(&passe).map(str::to_string).collect();
        let d_un_autre = |nom: &str| ouvert_dit(nom).is_some() && !ouvert_par(nom, &self.appareil);
        let mut tels_quels: BTreeSet<String> = (rideaux_dits(&self.project)
            .chain(rideaux_dits(&passe)))
        .filter(|nom| d_un_autre(nom) || self.reprise_demandee(nom))
        .map(str::to_string)
        .collect();
        for nom in alors.iter().filter(|n| !d_un_autre(n)) {
            let neuf = match vivant(&self.project, nom, &self.appareil) {
                Some(la) => la.to_string(),
                None => ferme_de(nom).unwrap_or_else(|| nom.clone()),
            };
            renomme_en(&mut passe, nom, &neuf);
            if est_d_ici(nom) && !est_d_ici(&neuf) {
                tels_quels.insert(neuf);
            }
        }
        // Avec ceux qu'ils contiennent aujourd'hui, à quelque profondeur.
        let dedans = rideaux_dits(&self.project)
            .filter(|nom| (self.rideaux_autour(nom).iter()).any(|r| tels_quels.contains(*r)));
        let dedans: Vec<String> = dedans.map(str::to_string).collect();
        tels_quels.extend(dedans);
        let ouverts = fiches(&passe).filter_map(|c| c.board_id.clone()).collect();
        for nom in &tels_quels {
            tel_que(&mut passe, &self.project, nom);
        }
        self.sans_ceux_d_un_rideau_reste_ouvert(&mut passe, ouverts);
        passe
    }

    /// **Un rideau d'alors, dans celui qui reste tel qu'aujourd'hui, a perdu sa membrane** : il reste lui aussi tel
    /// qu'aujourd'hui, ou absent. Rendu seul, plus rien ne l'ouvrirait ; la Time Machine l'a toujours. `ouverts` : ceux
    /// qui avaient alors leur membrane.
    fn sans_ceux_d_un_rideau_reste_ouvert(
        &self,
        passe: &mut Project,
        mut ouverts: BTreeSet<String>,
    ) {
        loop {
            let ouvert = |nom: &str| fiches(passe).any(|c| c.board_id.as_deref() == Some(nom));
            let perdu = rideaux_dits(passe).find(|nom| ouverts.contains(*nom) && !ouvert(nom));
            let Some(nom) = perdu.map(str::to_string) else {
                return;
            };
            tel_que(passe, &self.project, &nom);
            ouverts.remove(&nom);
        }
    }
}
