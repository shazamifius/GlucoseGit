//! **Le battement de l'écran, quand c'est le système qui le dit** (🐞 573). `winit` ne le connaît jamais sous Android : Glucose y gardait
//! 60 Hz, le plancher de la charte, et n'envoyait pas plus de soixante images par seconde à un écran qui en montre cent vingt.
//!
//! Le pont d'Android le dit ici, au lancement puis à chaque changement ; [`crate::app`] le lit à chaque image. Ailleurs, personne ne
//! dit rien, et rien ne change.

use std::time::Duration;

/// Le système dit que l'écran bat à cette période, en nanosecondes ; zéro ou moins ne dit rien.
pub fn dire(nanos: i64) {
    if let Some(ns) = u64::try_from(nanos).ok().filter(|ns| *ns > 0) {
        dit::poser(ns);
    }
}

/// La période que le système a dite en dernier, si un écran peut la tenir.
pub fn dite() -> Option<Duration> {
    let ns = Some(dit::lire()).filter(|ns| *ns > 0)?;
    Some(Duration::from_nanos(ns)).filter(|p| crate::cadence::croyable(*p))
}

#[cfg(not(test))]
mod dit {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    static NANOS: AtomicU64 = AtomicU64::new(0);

    pub fn poser(ns: u64) {
        NANOS.store(ns, Relaxed);
    }

    pub fn lire() -> u64 {
        NANOS.load(Relaxed)
    }
}

/// À chaque épreuve son écran : à tout le processus, l'une ferait tomber l'autre.
#[cfg(test)]
mod dit {
    thread_local!(static NANOS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });

    pub fn poser(ns: u64) {
        NANOS.set(ns);
    }

    pub fn lire() -> u64 {
        NANOS.get()
    }
}
