//! **Les lettres en route** : confiées au fil, pas encore revenues numérotées. Tant qu'il y en a, la salle n'a pas tout ce qui
//! s'est fait ici.
//!
//! La porte du canevas ([`crate::agents::publique::lien::canevas`]) s'en sert pour s'en aller : l'appareil qui prendra sa suite ne
//! lit que la salle. Elle ne lui passe donc la main qu'une fois ces lettres revenues, et la salle reste reliée jusque-là.

use super::Fil;
use crate::plateforme::websocket::relance::ECOUTE;
use crate::plateforme::websocket::Canal;
use std::collections::HashSet;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// **Le plus long qu'un départ attende la salle.** Un aller et retour en prend le dixième ; au-delà, on s'en va sans rien dire,
/// comme éteint net. *Nombre de ressenti : une fenêtre qui se ferme peut rester là ce temps.*
pub const DEPART: Duration = Duration::from_secs(2);

/// Ce que se partagent la boucle qui confie, le fil qui voit revenir, et la porte qui attend.
#[derive(Clone, Default)]
pub struct EnRoute {
    etat: Arc<(Mutex<Etat>, Condvar)>,
    /// Chacun de ceux-là en tient un : le fil voit ainsi s'il reste quelqu'un.
    tenu: Arc<()>,
}

#[derive(Default)]
struct Etat {
    /// Par leur nom. Une lettre que la salle a sautée y reste, jusqu'à ce qu'elle revienne sous ce même nom.
    noms: HashSet<String>,
    /// Le fil s'est arrêté : plus rien ne reviendra.
    finie: bool,
}

impl EnRoute {
    fn lire(&self) -> MutexGuard<'_, Etat> {
        self.etat.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn confier(&self, id: &str) {
        self.lire().noms.insert(id.to_string());
    }

    pub(super) fn revenue(&self, id: &str) {
        self.lire().noms.remove(id);
        self.etat.1.notify_all();
    }

    pub(super) fn finir(&self) {
        self.lire().finie = true;
        self.etat.1.notify_all();
    }

    /// **La salle a-t-elle tout, d'ici à ce délai ?**
    pub fn tout_arrive(&self, delai: Duration) -> bool {
        let attend = |e: &mut Etat| !e.noms.is_empty() && !e.finie;
        let (etat, _) = (self.etat.1)
            .wait_timeout_while(self.lire(), delai, attend)
            .unwrap_or_else(PoisonError::into_inner);
        etat.noms.is_empty()
    }

    /// Quelqu'un d'autre que le fil la tient-il encore ?
    fn attendue(&self) -> bool {
        Arc::strong_count(&self.tenu) > 1
    }
}

impl super::Lien {
    /// De quoi savoir si la salle a tout ce qui s'est fait ici.
    pub fn en_route(&self) -> EnRoute {
        self.en_route.clone()
    }
}

impl Fil {
    /// **On s'en va** : ce qu'on a ordonné avant part d'abord (fermer la salle), et la connexion reste tant que la porte du
    /// canevas, qui part aussi, regarde revenir les lettres.
    pub(super) fn partir(&mut self, canal: &mut dyn Canal, mut a_jour: bool) {
        let _ = self.faire_partir(canal, a_jour);
        let _ = self.faire_partir_le_registre(canal);
        let debut = Instant::now();
        while self.en_route.attendue() && debut.elapsed() < DEPART {
            let recu = canal.recevoir(ECOUTE);
            let suite = recu.and_then(|m| match m {
                Some(m) => self.recevoir(&m, canal, &mut a_jour),
                None => Ok(()),
            });
            if suite.is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;
