//! **Un état du passé, tel qu'il peut revenir aujourd'hui** : la Time Machine ramène ce que mon rideau contenait, jamais à qui il
//! était ouvert ; et rien de celui d'un autre.
//!
//! * Il était fermé, il est ouvert : il reste tel qu'aujourd'hui. Ce qui a été écrit fermé ne revient que fermé.
//! * Il était ouvert, il est fermé, ou n'est plus là : son contenu d'alors revient dans un rideau fermé.
//! * Ouvert depuis un autre appareil, ou sa reprise demandée, il reste tel qu'aujourd'hui.

use super::journal::difference;
use super::journal::partage::Nomme;
use super::noms_de_tableaux::{
    est_d_ici, ferme_de, ouvert_dit, ouvert_par, rideaux_dits, tel_que, vivant,
};
use super::rideau_ouvert::{fiches, renomme_en};
use super::{Store, Touches};
use crate::types::{Annotation, Project};
use std::collections::{BTreeSet, HashMap};

/// Ce que [`Store::restaurer_l_etat_montre`] a fait.
#[must_use = "un refus se lit : ce qui n'a pas pu revenir serait perdu sans un mot"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restauration {
    Faite,
    /// C'est déjà le présent : aucun geste.
    DejaLa,
    /// Un geste est ouvert, ou celui qui le demande ne peut que regarder.
    Refusee,
    /// Deux nœuds portent le même nom : la différence ne se dit pas, seuls les gestes retournés ramènent là.
    Abimee,
}

impl Store {
    /// **Ce que restaurer l'état `passe` changerait au document d'aujourd'hui** (🐞 420), par son nom. Rien si l'un des deux est abîmé.
    pub fn ce_que_changerait(&self, passe: &Project) -> Option<Touches> {
        let voulu = self.le_passe_au_present(self.regarde_d_ici(passe.clone()));
        Touches::entre(&self.project, &voulu)
    }

    /// **Fait de l'état `montre` l'état présent**, en un geste : ce que la Time Machine montrait, pas ce que les gestes retournés
    /// rendent (🐞 514). Un geste arrêté au bord du monde ne se retourne pas, un instantané peut dire plus que ses gestes : le
    /// chemin menait ailleurs, et l'écran disait « restauré ».
    pub fn restaurer_l_etat_montre(&mut self, mut montre: Project) -> Restauration {
        if self.journal.is_open() {
            return Restauration::Refusee;
        }
        let mut ramenes = std::mem::take(&mut montre.ramenes);
        let voulu = self.le_passe_au_present(self.regarde_d_ici(montre));
        let Some(change) = difference(&self.project, &voulu) else {
            return Restauration::Abimee;
        };
        if change.is_empty() {
            return Restauration::DejaLa;
        }
        let mut touches = Touches::default();
        touches.apprendre(&change.a_partager(&voulu));
        if !self.poser_en_un_geste(voulu, change) {
            return Restauration::Refusee;
        }
        // Un nœud au bord depuis longtemps, que ce retour ne change pas, a déjà été dit.
        ramenes.garder(|id| touches.contient(id));
        self.laisser_a_dire(ramenes);
        Restauration::Faite
    }

    /// **La mesure d'un nœud qu'aucun geste n'a touché depuis reste celle d'aujourd'hui** : ouvrir un document remesure ses textes, et
    /// les membranes qu'ils poussent, sans aucun geste. Restaurer rendait leur vieille hauteur, chez tous, sans que personne y ait
    /// touché.
    pub fn garder_les_mesures(&self, montre: &mut Project, touches: &Touches) {
        for b in &mut montre.boards {
            let Some(ici) = self.board(&b.id) else {
                continue;
            };
            let ici: HashMap<&str, &Annotation> =
                (ici.annotations.iter()).map(|a| (a.id(), a)).collect();
            for a in &mut b.annotations {
                let la = ici.get(a.id()).copied();
                if let Some(la) = la.filter(|la| !touches.contient(a.id()) && !a.differe_a_voir(la))
                {
                    a.clone_from(la);
                }
            }
        }
    }

    /// L'état `passe` vu d'où l'on est : ce qu'aucun geste ne porte (la caméra, les signets, l'onglet qu'on regarde, les dates)
    /// reste celui d'aujourd'hui.
    fn regarde_d_ici(&self, passe: Project) -> Project {
        let ici = &self.project;
        let mut p = Project {
            version: ici.version.clone(),
            collab_url: ici.collab_url.clone(),
            asset_channel_url: ici.asset_channel_url.clone(),
            created_at: ici.created_at,
            updated_at: ici.updated_at,
            ..passe
        };
        for b in &mut p.boards {
            let Some(la) = ici.boards.iter().find(|la| la.id == b.id) else {
                continue;
            };
            b.viewport = la.viewport;
            b.bookmarks.clone_from(&la.bookmarks);
            (b.created_at, b.updated_at) = (la.created_at, la.updated_at);
        }
        if p.boards.iter().any(|b| b.id == ici.active_board_id) {
            p.active_board_id.clone_from(&ici.active_board_id);
        }
        p
    }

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

#[cfg(test)]
mod tests;
