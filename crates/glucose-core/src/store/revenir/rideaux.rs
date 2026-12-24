//! **Mes rideaux et la salle s'accordent** avant que les documents se fondent. Seul l'appareil qui a ouvert un rideau y écrit : il
//! n'y a jamais deux versions à fondre, et trois cas suffisent.
//!
//! 1. *Ouvert depuis un autre appareil* : tel que la salle l'a, ou parti.
//! 2. *Ouvert d'ici, et la salle ne l'a pas* : il se ferme ici, avec ce qu'il contient. Son ouverture n'est jamais arrivée, ou un
//!    autre de mes appareils l'a retiré.
//! 3. *Fermé ici, et la salle a encore le nom qu'il ferme* : je l'ai repris loin d'elle. Le passé commun prend ce nom tel qu'elle
//!    l'a, et la fusion en fait un retrait.

use super::super::journal::fusion_projet::{fondre_le_document, FusionDuDocument};
use super::super::noms_de_tableaux::{
    est_d_ici, oter, ouvert_de, ouvert_dit, ouvert_par, rideau_dit, rideaux_dits, tel_que,
};
use super::super::rideau_ouvert::fiches;
use super::super::Store;
use crate::types::Project;

fn a(p: &Project, nom: &str) -> bool {
    p.boards.iter().any(|b| b.id == nom)
}

impl Store {
    /// Rend les propriétaires des rideaux que je voyais, et que la salle n'a plus.
    pub(super) fn accorder_mes_rideaux(
        &mut self,
        la_bas: &Project,
        ancetre: &mut Project,
    ) -> Vec<String> {
        let mut repris = Vec::new();
        let ici: Vec<String> = rideaux_dits(&self.project).map(str::to_string).collect();
        for nom in ici {
            if est_d_ici(&nom) {
                if let Some(ouvert) = ouvert_de(&nom).filter(|o| a(la_bas, o)) {
                    tel_que(ancetre, la_bas, &ouvert);
                }
            } else if ouvert_par(&nom, &self.appareil) {
                if a(&self.project, &nom) && !a(la_bas, &nom) {
                    self.refermer(std::slice::from_ref(&nom));
                    oter(ancetre, &nom);
                }
            } else {
                if !a(la_bas, &nom) {
                    repris.extend(self.montre_par_un_autre(&nom).map(str::to_string));
                }
                self.changer_d_un_bloc(|p| tel_que(p, la_bas, &nom));
                tel_que(ancetre, la_bas, &nom);
            }
        }
        self.accorder_ceux_que_j_ai_retires(la_bas, ancetre);
        repris
    }

    /// **Retiré ici, loin de la salle, avec sa membrane** : le passé commun le prend tel qu'elle l'a, et la fusion ne juge plus que
    /// la membrane. Celui d'un autre propriétaire ne se retire pas : il revient.
    fn accorder_ceux_que_j_ai_retires(&mut self, la_bas: &Project, ancetre: &mut Project) {
        let connus: Vec<String> = (rideaux_dits(ancetre).filter_map(ouvert_dit))
            .filter(|r| a(la_bas, r) && !a(&self.project, r))
            .map(str::to_string)
            .collect();
        for nom in connus {
            let fiche = fiches(la_bas).find(|c| c.board_id.as_deref() == Some(&nom));
            let a_moi = ouvert_par(&nom, &self.appareil)
                || fiche.is_some_and(|c| Some(&c.owner_id) == self.proprietaire.as_ref());
            if !a_moi {
                self.changer_d_un_bloc(|p| tel_que(p, la_bas, &nom));
            }
            tel_que(ancetre, la_bas, &nom);
        }
    }

    /// **La fusion, et une membrane qui revient ramène son rideau** : je l'avais retirée ici, un autre l'a changée là-bas, elle
    /// l'emporte. Seule, sa porte n'ouvrirait rien.
    pub(super) fn fondre_avec_les_rideaux(
        &mut self,
        ancetre: &Project,
        la_bas: &Project,
    ) -> FusionDuDocument {
        loop {
            let fusion = fondre_le_document(ancetre, &self.project, la_bas);
            let manquent: Vec<String> = (fiches(&fusion.projet))
                .filter_map(|c| c.board_id.as_deref().filter(|t| ouvert_dit(t) == Some(t)))
                .filter(|t| a(la_bas, t) && !a(&fusion.projet, t))
                .map(str::to_string)
                .collect();
            if manquent.is_empty() {
                return fusion;
            }
            self.changer_d_un_bloc(|p| {
                let siens =
                    |id: &str| rideau_dit(id).is_some_and(|r| manquent.iter().any(|m| m == r));
                let siens = la_bas
                    .boards
                    .iter()
                    .filter(|b| siens(&b.id) && !a(p, &b.id));
                let siens: Vec<_> = siens.cloned().collect();
                p.boards.extend(siens);
            });
        }
    }
}
