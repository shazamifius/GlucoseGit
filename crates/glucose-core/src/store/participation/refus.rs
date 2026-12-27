//! **La salle refuse que j'écrive** : ce que mes lettres en route deviennent, et ce que l'écran dit de mes rideaux.

use super::{portes, Participation};
use crate::store::journal::{Main, Transaction};
use crate::store::noms_de_tableaux::{
    est_d_ici, noms_sous, ouvert_dit, racine, renommer_partout, rideaux_dits,
};
use crate::store::rideau_ouvert::ouverts_dits;
use crate::store::Store;
use crate::types::Project;

impl Participation {
    /// Le document tel que la salle l'a : mes lettres en route défaites.
    fn sans_mes_lettres(&self, projet: &Project) -> Project {
        let mut la_bas = projet.clone();
        for (id, _, g, _) in self.en_attente.iter().rev() {
            if let Some(pose) = self.realises.get(id).or(g.as_ref()) {
                let _ = pose.inverse().appliquer_sans_balai(&mut la_bas);
            }
        }
        la_bas
    }
}

impl Store {
    /// **La salle refuse que j'écrive** : « ce code ne fait que lire ». Elle ne
    /// nomme pas la lettre, mais ce refus vaut pour toutes : aucune de celles qui attendent ne
    /// sera numérotée. Ce Glucose devient lecteur — ses gestes en attente se défont ici, et se
    /// disent comme ceux d'un lecteur ; les suivants se défont aussitôt (LECTEUR-1).
    ///
    /// Ce qu'elle a numéroté avant de refuser est arrivé avant : cela s'applique d'abord, et n'attend plus.
    pub fn la_salle_refuse_d_ecrire(&mut self) {
        self.appliquer_les_arrivees();
        let Store {
            partage: Some(p),
            journal,
            project,
            ..
        } = self
        else {
            return;
        };
        p.ecrivain = false;
        // Elles se défont ici : aucune ne doit plus partir.
        p.sortants.clear();
        // Une porte rendue tout à l'heure est l'une de ces lettres : le rideau la garde.
        let portes = portes::portes_de(project);
        let mut defait = Transaction::default();
        let mut ouverts = Vec::new();
        let sans_elles = p.sans_mes_lettres(project);
        for (id, _, g, _) in std::mem::take(&mut p.en_attente).iter().rev() {
            let Some(g) = g else { continue };
            // Une ouverture que la salle n'a pas ne se défait pas, elle se referme : ce que le rideau contenait était là avant
            // elle. Celui que la salle a reste ouvert.
            let la = |r: &&str| sans_elles.boards.iter().any(|b| b.id == **r);
            let neufs = ouverts_dits(g, true).filter(|r| !la(r));
            let neufs: Vec<String> = neufs.map(str::to_string).collect();
            if !neufs.is_empty() {
                ouverts.extend(neufs);
                p.realises.remove(id);
                continue;
            }
            let pose = p.realises.remove(id).unwrap_or_else(|| g.clone());
            defait
                .edits
                .extend(pose.inverse().appliquer(project).realisee.edits);
            p.defaits_au_lecteur += 1;
        }
        p.renvoyees.clear();
        if !defait.edits.is_empty() {
            journal.publier_de_la_salle(defait, Main::Humain, None);
            self.settle_navigation();
            self.bump_version();
        }
        self.refermer(&ouverts);
        self.reposer_mes_portes(portes);
        self.separer_ceux_qui_restent_ouverts();
    }

    /// **Rendu fermé par la Time Machine, et toujours ouvert dans la salle, qui a refusé son retrait** : ce sont désormais deux
    /// rideaux, et le fermé prend un nom à lui. Sous l'ancien, l'ouvert n'aurait plus de nom où se refermer.
    fn separer_ceux_qui_restent_ouverts(&mut self) {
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
}
