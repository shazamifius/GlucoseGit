//! **Le poids de l'histoire depuis le dernier instantané**, tenu par qui l'écrit (fiche 326).
//!
//! Un instantané s'écrit quand les gestes écrits depuis pèsent autant que lui
//! ([`super::super::ecriture`]). Le fil qui dessine ne pèse plus rien : il confie le geste brut,
//! et le scribe, qui l'encode, sait seul ce qu'il pèse dans le fichier. Il lève un drapeau quand
//! le compte est plein ; le fil qui dessine pose l'instantané à sa prochaine image, à la fin d'un
//! geste. Les gestes encodés entre le drapeau et l'arrivée de l'instantané le précèdent dans le
//! fichier : celui-ci remet le compte à zéro en arrivant, comme il l'a toujours fait.

use glucose_core::persist::histoire::nature;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub(super) struct Poids {
    /// Octets de gestes écrits depuis le dernier instantané, et taille de celui-ci.
    depuis: u64,
    taille: u64,
    du: Arc<AtomicBool>,
}

impl Poids {
    pub(super) fn new(depuis: u64, taille: u64, du: Arc<AtomicBool>) -> Self {
        Self { depuis, taille, du }
    }

    /// Le fichier a été récrit (fiche 331) : le compte repart de ce que sa relecture dit.
    pub(super) fn reprendre(&mut self, depuis: u64, taille: u64) {
        (self.depuis, self.taille) = (depuis, taille);
    }

    /// Celui qu'on a pris n'a pas pu s'écrire : un autre est dû.
    pub(super) fn redevoir(&self) {
        self.du.store(true, Ordering::Release);
    }

    /// Une entrée de cette nature et de ce poids vient de s'écrire.
    pub(super) fn compter(&mut self, quoi: u8, octets: usize) {
        let octets = octets as u64;
        if quoi == nature::INSTANTANE {
            (self.taille, self.depuis) = (octets, 0);
        } else if quoi == nature::GESTE {
            self.depuis += octets;
            if self.depuis >= self.taille {
                // Compté une fois : le drapeau reste levé jusqu'à ce qu'on le prenne.
                self.depuis = 0;
                self.du.store(true, Ordering::Release);
            }
        }
    }
}
