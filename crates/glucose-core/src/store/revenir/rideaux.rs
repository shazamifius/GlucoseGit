//! **Mes rideaux et la salle s'accordent** avant que les documents se fondent. Seul l'appareil qui a ouvert un rideau y écrit : il
//! n'y a jamais deux versions à fondre ; et il ne se reprend que dans la salle (`reprendre`) : jamais fermé ici et ouvert
//! là-bas. Deux cas suffisent.
//!
//! 1. *Ouvert depuis un autre appareil* : tel que la salle l'a, ou parti.
//! 2. *Ouvert d'ici, et la salle ne l'a pas* : il se ferme ici, avec ce qu'il contient. Son ouverture n'est jamais arrivée, ou un
//!    autre de mes appareils l'a retiré ; ou ma reprise lui est arrivée, et son retour s'est perdu.

use super::super::journal::fusion_projet::{fondre_le_document, FusionDuDocument};
use super::super::noms_de_tableaux::{
    oter, ouvert_dit, ouvert_par, rideau_dit, rideaux_dits, tel_que,
};
use super::super::rideau_ouvert::{fiches, fiches_de};
use super::super::Store;
use crate::types::Project;
use std::collections::BTreeSet;

fn a(p: &Project, nom: &str) -> bool {
    p.boards.iter().any(|b| b.id == nom)
}

/// Ces rideaux, puis ceux qui sont ouverts dedans, à quelque profondeur.
fn avec_ceux_du_dedans(p: &Project, mut noms: Vec<String>) -> Vec<String> {
    let mut i = 0;
    while i < noms.len() {
        let dedans = (p.boards.iter()).filter(|b| rideau_dit(&b.id) == Some(&noms[i]));
        let fiches = dedans.flat_map(|b| &b.annotations).flat_map(fiches_de);
        let ouverts = fiches.filter_map(|c| c.board_id.as_deref().and_then(ouvert_dit));
        let neufs: Vec<String> = (ouverts.filter(|r| !noms.iter().any(|n| n == r)))
            .map(str::to_string)
            .collect();
        noms.extend(neufs);
        i += 1;
    }
    noms
}

impl Store {
    /// Rend les propriétaires des rideaux que je voyais, et que la salle n'a plus.
    pub(super) fn accorder_mes_rideaux(
        &mut self,
        la_bas: &Project,
        ancetre: &mut Project,
    ) -> Vec<String> {
        let mut repris = Vec::new();
        // Un dossier d'un rideau dont je n'ai pas reçu l'ouverture le nomme aussi : il s'accorde avec lui.
        let ici: BTreeSet<String> = (self.project.boards.iter())
            .filter_map(|b| ouvert_dit(&b.id))
            .map(str::to_string)
            .collect();
        for nom in ici {
            if ouvert_par(&nom, &self.appareil) {
                if a(&self.project, &nom) && !a(la_bas, &nom) {
                    self.refermer(std::slice::from_ref(&nom));
                    oter(ancetre, &nom);
                }
                self.oublier_ce_que_j_y_ai_retire(&nom, la_bas, ancetre);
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

    /// **Un dossier que j'ai retiré de mon rideau ouvert part** : moi seul y écris, et ce que la salle en a de plus vient de moi. Le
    /// passé commun prend le tableau tel qu'elle l'a ; gardé, il ferait un onglet.
    fn oublier_ce_que_j_y_ai_retire(&self, nom: &str, la_bas: &Project, ancetre: &mut Project) {
        for b in (ancetre.boards.iter_mut()).filter(|b| rideau_dit(&b.id) == Some(nom)) {
            let garde = la_bas.boards.iter().find(|l| l.id == b.id);
            if let Some(l) = garde.filter(|l| !a(&self.project, &l.id)) {
                b.clone_from(l);
            }
        }
    }

    /// **Retiré ici, loin de la salle, avec sa membrane** : le passé commun le prend tel qu'elle l'a, et la fusion ne juge plus que
    /// la membrane. Celui d'un autre propriétaire ne se retire pas : il revient. Ceux qui se sont ouverts dedans depuis partent
    /// avec lui, qu'on les ait connus ou non.
    fn accorder_ceux_que_j_ai_retires(&mut self, la_bas: &Project, ancetre: &mut Project) {
        let connus: Vec<String> = (rideaux_dits(ancetre).filter_map(ouvert_dit))
            .filter(|r| a(la_bas, r) && !a(&self.project, r))
            .map(str::to_string)
            .collect();
        for nom in avec_ceux_du_dedans(la_bas, connus) {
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
                let siens =
                    |id: &str| rideau_dit(id).is_some_and(|r| manquent.iter().any(|m| m == r));
                let siens = la_bas
                    .boards
                    .iter()
                    .filter(|b| siens(&b.id) && !a(p, &b.id));
                let siens: Vec<_> = siens.cloned().collect();
                p.boards.extend(siens);
            });
            ramenes = manquent;
        }
    }
}
