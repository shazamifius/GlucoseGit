//! **Ce que cet appareil retient de ses rideaux ouverts** (PARTAGE-4), à côté du code de la salle : ceux dont la reprise est
//! demandée, et ceux qu'il a retirés. Jamais dans le document : une copie du fichier, ailleurs, ne reprend rien.

use super::{lire, retenir};
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use glucose_core::store::Store;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MesRideaux {
    reprises: BTreeSet<String>,
    retires: BTreeSet<String>,
}

impl MesRideaux {
    pub fn de(store: &Store) -> Self {
        Self {
            reprises: store.reprises.clone(),
            retires: store.rideaux_retires.clone(),
        }
    }

    /// Une version d'avant ne les écrivait pas : aucun.
    pub(super) fn lus(souvenir: &Json) -> Self {
        let noms = |cle| match souvenir.get(cle) {
            Some(Json::Liste(noms)) => (noms.iter())
                .filter_map(|n| n.as_str().map(str::to_string))
                .collect(),
            _ => BTreeSet::new(),
        };
        Self {
            reprises: noms("rideaux_a_reprendre"),
            retires: noms("rideaux_retires"),
        }
    }

    pub(super) fn ecrits(&self) -> [(&'static str, Json); 2] {
        let noms = |s: &BTreeSet<String>| Json::Liste(s.iter().map(Json::texte).collect());
        [
            ("rideaux_a_reprendre", noms(&self.reprises)),
            ("rideaux_retires", noms(&self.retires)),
        ]
    }
}

impl GlucoseApp {
    /// Le document s'ouvre : ce que cet appareil en retenait.
    pub(super) fn retrouver_mes_rideaux(&mut self, retenus: MesRideaux) {
        self.store.reprises.clone_from(&retenus.reprises);
        self.store.rideaux_retires.clone_from(&retenus.retires);
        self.lancement.agents.rideaux_retenus = retenus;
    }

    /// **Dès que cela change**, sans attendre la borne : Glucose tué juste après, la demande tient. Sans réseau aussi, où rien
    /// d'autre ne s'écrit de la salle.
    pub(crate) fn retenir_mes_rideaux(&mut self) {
        let rideaux = MesRideaux::de(&self.store);
        if rideaux == self.lancement.agents.rideaux_retenus {
            return;
        }
        let Some(document) = self.document_du_canevas() else {
            return;
        };
        let Some(mut s) = lire(&self.disque.canevas, &document) else {
            return;
        };
        s.rideaux.clone_from(&rideaux);
        // Un échec se redit au prochain changement ; la demande, elle, tient tant que Glucose est ouvert.
        match retenir(&self.disque.canevas, &document, Some(&s)) {
            Ok(()) => self.lancement.agents.rideaux_retenus = rideaux,
            Err(e) => crate::dire_erreur!("[Glucose] rideaux partagés : pas retenus ({e})"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{document_partage, relancer, souvenir};
    use super::*;
    use crate::persist::disque::tests::dossier;

    /// **La demande tient à travers un arrêt net**, dès qu'elle est faite et sans réseau ; retirée, elle ne revient pas.
    #[test]
    fn partager_4_une_reprise_demandee_survit_a_un_arret_net() {
        let d = dossier("canevas-reprise-de-rideau");
        let (mut app, chemin, _) = document_partage(&d);
        let attendu = MesRideaux {
            reprises: BTreeSet::from(["rideau-r1~appareil0a-k3-1".to_string()]),
            retires: BTreeSet::from(["rideau-r2~appareil0a-k3-2".to_string()]),
        };
        app.store.reprises.clone_from(&attendu.reprises);
        app.store.rideaux_retires.clone_from(&attendu.retires);
        app.suivre_mes_rideaux();
        let garde = |d| souvenir(d, &chemin).expect("le souvenir").rideaux;
        assert_eq!(garde(&d), attendu);
        drop(app);
        let mut relance = relancer(&d);
        assert_eq!(MesRideaux::de(&relance.store), attendu);
        relance.store.reprises.clear();
        relance.store.rideaux_retires.clear();
        relance.suivre_mes_rideaux();
        assert_eq!(garde(&d), MesRideaux::default());
    }
}
