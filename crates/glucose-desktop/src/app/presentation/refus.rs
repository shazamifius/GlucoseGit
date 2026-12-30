//! **Une image refusée se redemande, sans harceler la carte.**
//!
//! Un refus se répare souvent à l'image suivante : le premier se redemande tout de suite, sinon la vue reste figée. Mais une surface
//! refusée à chaque fois se reconfigurait à chaque tour, aussi vite que le processeur tourne : la carte qui peine en recevait plus.
//! Dès le deuxième refus de suite, l'attente est d'un balayage de l'écran, puis double, jusqu'à une seconde.

use std::time::{Duration, Instant};

/// Au plus, entre deux essais : ce que `wgpu` attend lui-même une image de la surface (`FRAME_TIMEOUT_MS`).
const AU_PLUS: Duration = Duration::from_secs(1);

/// Les refus de suite, et quand redemander une image.
#[derive(Default)]
pub struct Refus {
    de_suite: u32,
    reprise: Option<Instant>,
}

impl Refus {
    /// L'image est refusée. Rend vrai s'il faut la redemander tout de suite.
    pub(super) fn refusee(&mut self, maintenant: Instant, balayage: Duration) -> bool {
        let doublements = self.de_suite.checked_sub(1);
        self.de_suite = self.de_suite.saturating_add(1);
        self.reprise = doublements.map(|n| {
            let attente = balayage.saturating_mul(2u32.saturating_pow(n));
            maintenant + attente.min(AU_PLUS)
        });
        self.reprise.is_none()
    }

    /// Une image s'est montrée, ou personne ne la verrait : rien n'est plus dû.
    pub(super) fn oublier(&mut self) {
        *self = Self::default();
    }

    /// Ce qu'il reste à attendre avant de redemander ; zéro quand c'est l'heure, une seule fois.
    pub(super) fn reste(&mut self, maintenant: Instant) -> Option<Duration> {
        let reste = self.reprise?.saturating_duration_since(maintenant);
        if reste.is_zero() {
            self.reprise = None;
        }
        Some(reste)
    }
}
