//! **Mes rideaux et la salle s'accordent** avant que les documents se fondent. Seul l'appareil qui a ouvert un rideau y écrit : il
//! n'y a jamais deux versions à fondre ; et il ne se reprend que dans la salle (`reprendre`) : jamais fermé ici et ouvert
//! là-bas. Deux cas suffisent.
//!
//! 1. *Ouvert depuis un autre appareil* : tel que la salle l'a, ou parti.
//! 2. *Ouvert d'ici, et la salle ne l'a pas* : il se ferme ici, avec ce qu'il contient. Son ouverture n'est jamais arrivée, ou un
//!    autre de mes appareils l'a retiré ; ou ma reprise lui est arrivée, et son retour s'est perdu.

use super::super::journal::fusion_projet::{fondre_le_document, FusionDuDocument};
use super::super::noms_de_tableaux::{
    est_d_ici, noms_sous, oter, ouvert_dit, ouvert_par, racine, renommer_partout, rideaux_dits,
    tel_que,
};
use super::super::rideau_ouvert::fiches;
use super::super::Store;
use crate::types::Project;
use std::collections::BTreeSet;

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
        let ici: BTreeSet<String> = (rideaux_dits(&self.project).filter_map(ouvert_dit))
            .map(str::to_string)
            .collect();
        for nom in ici {
            if ouvert_par(&nom, &self.appareil) {
                if a(&self.project, &nom) && !a(la_bas, &nom) {
                    self.refermer(std::slice::from_ref(&nom));
                    oter(ancetre, &nom);
                }
            } else {
                if a(&self.project, &nom) && !a(la_bas, &nom) {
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

    /// **Rendu fermé par la Time Machine, et toujours ouvert dans la salle, qui n'a pas pris son retrait** : ce sont désormais deux
    /// rideaux, et le fermé prend un nom à lui. Sous l'ancien, l'ouvert n'aurait plus de nom où se refermer.
    ///
    /// Qui écrit le retire ou le ferme : ses gestes partent.
    pub(super) fn separer_ceux_qui_restent_ouverts(&mut self) {
        if !self.lecteur() {
            return;
        }
        let noms = || rideaux_dits(&self.project);
        let ouvert = |r: &&str| noms().any(|o| ouvert_dit(o).is_some() && racine(o) == racine(r));
        let fermes = noms().filter(|r| est_d_ici(r)).filter(ouvert);
        let fermes: Vec<String> = fermes.map(str::to_string).collect();
        for ferme in fermes {
            let neuf = self.nommer_un_rideau();
            let neufs = noms_sous(&self.project, &ferme, &neuf);
            self.sans_le_dire(|s| s.changer_d_un_bloc(|p| renommer_partout(p, &neufs)));
        }
    }

    /// **La fusion, et une membrane qui revient ramène son rideau** : je l'avais retirée ici, un autre l'a changée là-bas, elle
    /// l'emporte. Seule, sa porte n'ouvrirait rien.
    pub(super) fn fondre_avec_les_rideaux(
        &mut self,
        ancetre: &Project,
        la_bas: &Project,
    ) -> FusionDuDocument {
        let mut ramenes: Vec<String> = Vec::new();
        loop {
            let fusion = fondre_le_document(ancetre, &self.project, la_bas);
            let manquent: Vec<String> = (fiches(&fusion.projet))
                .filter_map(|c| c.board_id.as_deref().filter(|t| ouvert_dit(t) == Some(t)))
                .filter(|t| a(la_bas, t) && !a(&fusion.projet, t))
                .map(str::to_string)
                .collect();
            // Un document abîmé ne se change pas : les mêmes manqueraient sans fin.
            if manquent.is_empty() || manquent == ramenes {
                return fusion;
            }
            self.changer_d_un_bloc(|p| {
                let siens = la_bas.boards.iter().filter(|b| manquent.contains(&b.id));
                let siens: Vec<_> = siens.filter(|b| !a(p, &b.id)).cloned().collect();
                p.boards.extend(siens);
            });
            ramenes = manquent;
        }
    }
}
