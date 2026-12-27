//! **Ce que cet appareil retient de ses rideaux ouverts** (PARTAGE-4), à côté du code de la salle : ceux qu'il a
//! retirés avec leur membrane. Jamais dans le document : une copie du fichier, ailleurs, n'en retire aucun.

use super::{lire, retenir};
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use glucose_core::store::Store;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MesRideaux {
    retires: BTreeSet<String>,
}

impl MesRideaux {
    pub fn de(store: &Store) -> Self {
        Self {
            retires: store.rideaux_retires.clone(),
        }
    }

    /// Une version d'avant ne les écrivait pas : aucun.
    pub(super) fn lus(souvenir: &Json) -> Self {
        let retires = match souvenir.get("rideaux_retires") {
            Some(Json::Liste(noms)) => (noms.iter())
                .filter_map(|n| n.as_str().map(str::to_string))
                .collect(),
            _ => BTreeSet::new(),
        };
        Self { retires }
    }

    pub(super) fn ecrits(&self) -> (&'static str, Json) {
        let noms = self.retires.iter().map(Json::texte).collect();
        ("rideaux_retires", Json::Liste(noms))
    }
}

impl GlucoseApp {
    /// Le document s'ouvre : ce que cet appareil en retenait.
    pub(super) fn retrouver_mes_rideaux(&mut self, retenus: MesRideaux) {
        self.store.rideaux_retires.clone_from(&retenus.retires);
        self.lancement.agents.rideaux_retenus = retenus;
    }

    /// **Dès que cela change**, sans attendre la borne : Glucose tué juste après, le rideau retiré ne revient pas.
    /// Sans réseau aussi, où rien d'autre ne s'écrit de la salle.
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
        // Un retour coupé défait aussi ce retrait-là : l'état d'avant lui garde les siens.
        match s.en_cours.as_mut() {
            Some(retour) => retour.apres.rideaux.clone_from(&rideaux),
            None => s.rideaux.clone_from(&rideaux),
        }
        // Un échec se redit au prochain changement ; le retrait, lui, tient tant que Glucose est ouvert.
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

    /// **Un rideau retiré le reste à travers un arrêt net**, dès qu'il l'est et sans réseau.
    #[test]
    fn partager_4_un_rideau_retire_le_reste_apres_un_arret_net() {
        let d = dossier("canevas-rideau-retire");
        let (mut app, chemin, _) = document_partage(&d);
        let attendu = MesRideaux {
            retires: BTreeSet::from(["rideau-r2~appareil0a-k3-2".to_string()]),
        };
        app.store.rideaux_retires.clone_from(&attendu.retires);
        app.suivre_mes_rideaux();
        let garde = |d| souvenir(d, &chemin).expect("le souvenir").rideaux;
        assert_eq!(garde(&d), attendu);
        drop(app);
        let mut relance = relancer(&d);
        assert_eq!(MesRideaux::de(&relance.store), attendu);
        relance.store.rideaux_retires.clear();
        relance.suivre_mes_rideaux();
        assert_eq!(garde(&d), MesRideaux::default());
    }
}
