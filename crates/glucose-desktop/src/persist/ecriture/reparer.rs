//! **La réparation qui demande** (fiche 334), du côté du document qui s'écrit : combien
//! d'en-têtes attendent sa réponse, la réparation confiée au scribe, et ses octets remis.

use super::Ecriture;
use crate::persist::scribe::{EnPlace, Ordre, Reparation};
use std::sync::mpsc::Receiver;

impl Ecriture {
    /// Combien d'en-têtes abîmés attendaient sa réponse à l'ouverture.
    pub fn a_reparer(&self) -> usize {
        self.scribe.a_reparer()
    }

    /// **Réparer**, sans l'attendre : la réponse viendra par là.
    pub fn reparer(&mut self) -> Receiver<Result<Reparation, String>> {
        self.liberer();
        self.scribe.reparer()
    }

    /// **Remettre ces octets à leur place** : défaire une réparation, ou la refaire.
    pub fn recrire(&mut self, octets: EnPlace) {
        self.liberer();
        self.scribe.envoyer(Ordre::Recrire(octets));
    }
}
