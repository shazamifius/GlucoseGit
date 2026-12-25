//! **Le jour où l'on est arrivé dans le canevas d'un autre**, écrit une fois dans le fichier : ce qui s'y était fait avant porte
//! l'heure où on l'a reçu, et la Time Machine le dit.

use super::Ecriture;
use crate::app::GlucoseApp;
use crate::persist::now_millis;
use glucose_core::persist::histoire::{contenu_arrivee, nature};

impl Ecriture {
    fn arrivee(&self, instant: i64) {
        self.envoyer(nature::ARRIVEE, contenu_arrivee(instant));
    }
}

impl GlucoseApp {
    /// **Après les gestes d'avant, jamais au milieu d'eux** : ceux que retient un geste ouvert, ou un disque plein, porteraient
    /// une heure plus tardive, et passeraient pour faits depuis.
    pub(in crate::persist) fn dire_l_arrivee(&mut self) {
        if !self.disque.arrivee_a_dire || self.store.des_arrivees_attendent() {
            return;
        }
        if let Some(e) = &self.disque.ecriture {
            e.arrivee(now_millis());
            self.disque.arrivee_a_dire = false;
        }
    }
}
