//! **Dire qu'il y a du neuf à montrer** : un ouvrier qui rend une photo réveille la boucle, une
//! seule fois jusqu'à ce qu'une image l'ait prise.
//!
//! Sans lui, la seule façon de voir paraître une photo était de redessiner jusqu'à ce qu'elle
//! soit là : 500 à 1 900 images par seconde pour un écran qui en montre soixante, tant que mille
//! photos se décodaient.

use crate::plateforme::Reveil;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::OnceLock;

/// Ce que les ouvriers et la boucle se disent.
#[derive(Default)]
pub(super) struct Annonce {
    /// Un ouvrier a rendu de quoi montrer, et aucune image ne l'a encore pris.
    du_neuf: AtomicBool,
    /// De quoi réveiller la boucle. Rien dans les épreuves et les bancs, qui n'en ont pas.
    reveil: OnceLock<Reveil>,
}

impl Annonce {
    /// Le premier branché reste : la bande des rideaux rebranche le même à chaque image.
    pub(super) fn brancher(&self, reveil: Reveil) {
        let _ = self.reveil.set(reveil);
    }

    pub(super) fn reveil(&self) -> Option<Reveil> {
        self.reveil.get().cloned()
    }

    /// **Il y a du neuf** — dit par l'ouvrier, **après** l'avoir rendu : la boucle qui se
    /// réveille le trouve à coup sûr.
    pub(super) fn dire(&self) {
        if !self.du_neuf.swap(true, SeqCst) {
            if let Some(reveil) = self.reveil.get() {
                reveil();
            }
        }
    }

    pub(super) fn entendue(&self) -> bool {
        self.du_neuf.load(SeqCst)
    }

    /// **Une image prend tout** — dit **avant** de vider la file : ce qui arrive pendant qu'elle
    /// se vide se redit, au pire pour rien, et ne se perd jamais.
    pub(super) fn prendre(&self) {
        self.du_neuf.store(false, SeqCst);
    }
}
