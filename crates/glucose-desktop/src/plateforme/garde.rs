//! **La garde de la porte** (🐞 141, option A, fiche 376) : tant que la porte aux IA publiques est
//! ouverte, la plateforme garde Glucose éveillé quand on passe à une autre application.
//!
//! Sous Android, un téléphone gèle l'application qu'on quitte : la porte se fermait dès qu'on
//! ouvrait l'appli Claude pour s'y relier. La garde y est un service au premier plan
//! (`PorteOuverte.java`, type `specialUse`) et sa notification, dont le bouton « Fermer la porte »
//! revient ici ([`demander_la_fermeture`]). La porte se ferme **sur ce fil-là**, par la fermeture
//! que la porte a confiée en prenant la garde : la boucle de Glucose, en pause derrière une autre
//! appli, ne l'entendrait pas — winit 0.30 ignore un réveil tant que l'appli est en pause
//! (`platform_impl/android`, « We also ignore wake ups while suspended »). Glucose, à son retour,
//! range la porte fermée comme le menu ([`fermeture_demandee`]).
//! Ailleurs, rien n'est branché : un ordinateur ne gèle pas une fenêtre qu'on quitte.
//!
//! **Seulement pendant que la porte est ouverte, jamais au-delà** (décidé par le chef) : la garde
//! naît à l'ouverture, et part à la fermeture.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Ce que la plateforme fait de la garde : `true`, la prendre ; `false`, la rendre.
type Gardien = Box<dyn Fn(bool) + Send>;

/// **Ce qui ferme la porte**, depuis n'importe quel fil.
pub type Fermer = Box<dyn Fn() + Send>;

/// La garde branchée ; la fermeture de la porte tant qu'elle est gardée ; la fermeture faite
/// par la notification, que la boucle n'a pas encore rangée.
struct Etat {
    gardien: Mutex<Option<Gardien>>,
    porte: Mutex<Option<Fermer>>,
    fermer: AtomicBool,
}

impl Etat {
    const fn neuf() -> Self {
        Self {
            gardien: Mutex::new(None),
            porte: Mutex::new(None),
            fermer: AtomicBool::new(false),
        }
    }
}

/// Une par processus : la notification parle d'un autre fil que la boucle.
#[cfg(not(test))]
static ETAT: Etat = Etat::neuf();
// Une par fil dans les épreuves : chacune a son application, aucune ne lit la demande d'une autre.
#[cfg(test)]
thread_local! {
    static ETAT: Etat = const { Etat::neuf() };
}

fn avec<R>(f: impl FnOnce(&Etat) -> R) -> R {
    #[cfg(not(test))]
    return f(&ETAT);
    #[cfg(test)]
    ETAT.with(f)
}

static REVEIL: OnceLock<super::Reveil> = OnceLock::new();

/// **Branche la garde de cette plateforme** ; la dernière branchée sert (une activité neuve).
pub fn installer(gardien: Gardien) {
    avec(|e| *e.gardien.lock().unwrap_or_else(PoisonError::into_inner) = Some(gardien));
}

/// De quoi réveiller la boucle quand la notification demande la fermeture : Glucose dort
/// peut-être derrière une autre application.
pub fn brancher(reveil: super::Reveil) {
    let _ = REVEIL.set(reveil);
}

/// **La porte s'ouvre : la garde la prend**, avec de quoi la fermer. Rend `false` quand aucune
/// garde n'est branchée.
pub fn prendre(fermer: Fermer) -> bool {
    avec(|e| *e.porte.lock().unwrap_or_else(PoisonError::into_inner) = Some(fermer));
    signaler(true)
}

/// **La porte se ferme : la garde part.** Une garde déjà rendue ne se rend pas deux fois.
pub fn rendre() -> bool {
    let tenue = avec(|e| {
        e.porte
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    })
    .is_some();
    tenue && signaler(false)
}

fn signaler(ouverte: bool) -> bool {
    avec(|e| {
        let gardien = e.gardien.lock().unwrap_or_else(PoisonError::into_inner);
        gardien.as_ref().map(|g| g(ouverte)).is_some()
    })
}

/// **« Fermer la porte », touché dans la notification** : la porte se ferme ici, tout de suite,
/// et la garde part ; la boucle rangera le reste à son prochain tour.
pub fn demander_la_fermeture() {
    let fermer = avec(|e| {
        e.porte
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    });
    let Some(fermer) = fermer else {
        return;
    };
    fermer();
    signaler(false);
    avec(|e| e.fermer.store(true, Ordering::Release));
    if let Some(reveil) = REVEIL.get() {
        reveil();
    }
}

/// **La fermeture est-elle demandée ?** Une seule fois par demande.
pub fn fermeture_demandee() -> bool {
    avec(|e| e.fermer.swap(false, Ordering::AcqRel))
}

#[cfg(test)]
mod tests;
