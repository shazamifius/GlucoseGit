//! **Un appel à la carte graphique qui ne revient jamais** (🐞 483) : le pilote garde le fil de la fenêtre, plus rien ne se dit, et
//! la session finit « interrompue » sans dire où. `wgpu` n'y met pas de délai.
//!
//! Chaque appel qui peut attendre dit quand il part et quand il revient. Le fil d'écriture, qui tourne encore, passe voir : le même
//! appel trouvé en cours deux fois de suite s'écrit, sur le disque, avant que l'appareil s'éteigne. **Rien ne se réveille quand rien
//! ne se dessine** : la ronde s'arrête quand aucune image n'est partie depuis la précédente, et la première image la relance.

use super::enregistrement::travail::Travail;
use super::Ordre;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

/// Les appels qui peuvent retenir le fil de la fenêtre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appel {
    /// Demander une image libre.
    Acquerir,
    /// Lui confier ce qu'il faut dessiner.
    Soumettre,
    /// Lui rendre l'image à montrer.
    Presenter,
    /// Attendre qu'elle ait fini.
    Attendre,
}

const NOMS: [Travail; 4] = [
    Travail::CarteAcquerir,
    Travail::CarteSoumettre,
    Travail::CartePresenter,
    Travail::CarteAttendre,
];

/// Ce que le fil de la fenêtre dit, et que le fil d'écriture lit.
pub struct Guet {
    /// Entre deux passages.
    delai: Duration,
    /// Une ronde est en cours.
    eveille: AtomicBool,
    dessinees: AtomicU64,
    appels: AtomicU64,
    /// Le numéro de l'appel en cours et sa sorte ; zéro : aucun.
    en_cours: AtomicU64,
}

/// Celui de Glucose. **Deux secondes** : `wgpu` rend de lui-même au bout d'une seconde une image qui ne vient pas
/// (`FRAME_TIMEOUT_MS`), et l'attente d'un travail aussi ; ce qui dure plus n'est pas une attente prévue.
pub static LE_GUET: Guet = Guet::nouveau(Duration::from_secs(2));

/// Ce que le passage d'avant a vu, et quand passer de nouveau.
pub(super) struct Ronde {
    dessinees: u64,
    en_cours: u64,
    due: Instant,
}

impl Ronde {
    pub(super) fn reste(&self, maintenant: Instant) -> Duration {
        self.due.saturating_duration_since(maintenant)
    }
}

/// L'appel est revenu, même par une panique.
struct Revenu<'a>(&'a AtomicU64);

impl Drop for Revenu<'_> {
    fn drop(&mut self) {
        self.0.store(0, SeqCst);
    }
}

impl Guet {
    const fn nouveau(delai: Duration) -> Self {
        Self {
            delai,
            eveille: AtomicBool::new(false),
            dessinees: AtomicU64::new(0),
            appels: AtomicU64::new(0),
            en_cours: AtomicU64::new(0),
        }
    }

    /// Fait cet appel, sous les yeux du guet.
    pub fn pendant<T>(&self, quoi: Appel, faire: impl FnOnce() -> T) -> T {
        let numero = self.appels.fetch_add(1, SeqCst) + 1;
        let sorte = numero * NOMS.len() as u64 + quoi as u64;
        self.en_cours.store(sorte, SeqCst);
        let _revenu = Revenu(&self.en_cours);
        faire()
    }

    /// Une image commence. Vrai si personne ne faisait la ronde : il faut la demander.
    pub(super) fn une_image(&self) -> bool {
        self.dessinees.fetch_add(1, SeqCst);
        !self.eveille.swap(true, SeqCst)
    }

    /// La ronde s'arrête : la prochaine image la redemandera.
    pub(super) fn dormir(&self) {
        self.eveille.store(false, SeqCst);
    }

    pub(super) fn commencer(&self, maintenant: Instant) -> Ronde {
        Ronde {
            dessinees: self.dessinees.load(SeqCst),
            en_cours: self.en_cours.load(SeqCst),
            due: maintenant + self.delai,
        }
    }

    /// **Un passage**, s'il est l'heure : la ronde qui continue, et l'appel que le passage d'avant avait déjà trouvé en cours. Il ne
    /// se dit qu'une fois : le fil de la fenêtre y est encore, et sa prochaine image relancera la ronde.
    pub(super) fn passer(
        &self,
        avant: Ronde,
        maintenant: Instant,
    ) -> (Option<Ronde>, Option<Travail>) {
        if maintenant < avant.due {
            return (Some(avant), None);
        }
        let ici = self.commencer(maintenant);
        if ici.en_cours != 0 && ici.en_cours == avant.en_cours {
            self.dormir();
            let sorte = (ici.en_cours % NOMS.len() as u64) as usize;
            return (None, Some(NOMS[sorte]));
        }
        if ici.en_cours != 0 || ici.dessinees != avant.dessinees {
            return (Some(ici), None);
        }
        self.dormir();
        // Une image partie juste avant ce sommeil l'a cru éveillé, et n'a rien demandé.
        if self.dessinees.load(SeqCst) != ici.dessinees && !self.eveille.swap(true, SeqCst) {
            return (Some(ici), None);
        }
        (None, None)
    }
}

impl crate::chronique::Chronique {
    /// Une image commence : le guet de la carte passe tant qu'il en part.
    pub fn guetter_la_carte(&self) {
        let Some(boite) = &self.boite else {
            return;
        };
        if LE_GUET.une_image() {
            if let Some(vers) = &boite.vers {
                let _ = vers.send(Ordre::Guetter);
            }
        }
    }
}

#[cfg(test)]
mod tests;
