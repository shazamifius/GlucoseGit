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
    compte: Compte,
    du: Arc<AtomicBool>,
}

/// Octets de gestes écrits depuis le dernier instantané, et taille de celui-ci ; et s'ils l'ont égalé.
#[derive(Clone, Copy)]
pub(super) struct Compte {
    depuis: u64,
    taille: u64,
    plein: bool,
}

impl Compte {
    pub(super) fn de(depuis: u64, taille: u64) -> Self {
        Self {
            depuis,
            taille,
            plein: false,
        }
    }
}

impl Poids {
    pub(super) fn new(compte: Compte, du: Arc<AtomicBool>) -> Self {
        Self { compte, du }
    }

    pub(super) fn compte(&self) -> Compte {
        self.compte
    }

    /// Le fichier a été récrit (fiche 331), ou il est revenu en arrière : le compte repart de là.
    pub(super) fn reprendre(&mut self, compte: Compte) {
        self.compte = compte;
    }

    /// Celui qu'on a pris n'a pas pu s'écrire : un autre est dû.
    pub(super) fn redevoir(&self) {
        self.du.store(true, Ordering::Release);
    }

    /// Une entrée de cette nature et de ce poids vient de s'écrire.
    pub(super) fn compter(&mut self, quoi: u8, octets: usize) {
        let (c, octets) = (&mut self.compte, octets as u64);
        if quoi == nature::INSTANTANE {
            *c = Compte::de(0, octets);
        } else if quoi == nature::GESTE {
            c.depuis += octets;
            if c.depuis >= c.taille {
                // Compté une fois : le drapeau reste levé jusqu'à ce qu'on le prenne.
                (c.depuis, c.plein) = (0, true);
            }
        }
    }

    /// Ce qu'on a compté est sur le disque : le drapeau peut se lever. Compté sur une poussée ratée, il se relèverait à
    /// chaque essai, et les instantanés s'empileraient.
    pub(super) fn pousse(&mut self) {
        if std::mem::take(&mut self.compte.plein) {
            self.redevoir();
        }
    }
}
