//! **Un lien qui se relie encore** — la porte publique (`agents/publique/lien.rs`) et la salle
//! (`salle/lien.rs`) : une seule loi pour les deux, ici (fiche 371 ; ils l'avaient chacun en copie).
//!
//! # Vivant ou pas
//!
//! Toutes les [`PING`], le lien envoie `ping` ; le relais répond `pong` sans se réveiller (rien ne
//! se paie). Sans réponse après [`PONG_MAX`], la connexion est morte — un réseau coupé ne le dit
//! pas toujours — et le lien en ouvre une autre. Entre deux essais, l'attente double, d'une
//! seconde à une minute : un relais absent n'est pas martelé.
//!
//! # Une pause qui dort
//!
//! L'arrêt et l'essai pressé ([`Signaux`]) **réveillent** la pause : elle dort jusqu'à son terme
//! ou jusqu'à eux. Elle guettait deux drapeaux toutes les 100 ms — dix réveils par seconde et par
//! lien tant que le relais restait absent, sur un téléphone compris (fiche 371, reste ; fiche 383).

use super::Canal;
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// L'intervalle du ping : bien sous la minute d'attente d'une réception (WinHTTP) et le délai où
/// une box oublie une connexion muette.
const PING: Duration = Duration::from_secs(20);
/// Le pong doit être revenu avant.
const PONG_MAX: Duration = Duration::from_secs(10);
/// L'attente la plus courte entre deux essais : après une connexion, ou un essai pressé.
const PAUSE_MIN: Duration = Duration::from_secs(1);
/// L'attente la plus longue.
const PAUSE_MAX: Duration = Duration::from_secs(60);
/// Ce qu'un tour de connexion attend un message, avant de regarder ce qu'il a à envoyer.
pub const ECOUTE: Duration = Duration::from_millis(25);

/// **Ce qui réveille un lien** : l'arrêt (le lien lâché, la porte fermée), et l'essai pressé
/// ([`crate::salle::lien::Lien::eprouver`]). Partagé entre la boucle et le fil du lien.
#[derive(Default)]
pub struct Signaux {
    etat: Mutex<Etat>,
    reveil: Condvar,
}

#[derive(Default)]
struct Etat {
    arret: bool,
    presse: bool,
}

impl Signaux {
    fn lire(&self) -> MutexGuard<'_, Etat> {
        self.etat.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Arrêter le lien : la pause en cours finit, et aucune connexion ne se rouvre.
    pub fn arreter(&self) {
        self.lire().arret = true;
        self.reveil.notify_all();
    }

    /// Éprouver le lien tout de suite : un ping part au prochain tour ; coupé, la pause finit.
    pub fn presser(&self) {
        self.lire().presse = true;
        self.reveil.notify_all();
    }

    pub fn arrete(&self) -> bool {
        self.lire().arret
    }

    /// Le lien a-t-il été pressé, sans que le fil l'ait encore lu ?
    #[cfg(test)]
    pub fn presse(&self) -> bool {
        self.lire().presse
    }

    /// Lit l'essai pressé, et le consomme.
    pub fn prendre_la_presse(&self) -> bool {
        std::mem::take(&mut self.lire().presse)
    }
}

/// **L'attente entre deux essais.**
pub struct Relance {
    pause: Duration,
}

impl Default for Relance {
    fn default() -> Self {
        Self { pause: PAUSE_MIN }
    }
}

impl Relance {
    /// La pause qui vient.
    #[cfg(test)]
    pub fn pause(&self) -> Duration {
        self.pause
    }

    /// Relié : la série d'échecs est finie, la prochaine pause sera la plus courte.
    pub fn relie(&mut self) {
        self.pause = PAUSE_MIN;
    }

    /// **La pause avant l'essai suivant** : elle dort jusqu'à son terme, ou jusqu'à ce qu'un
    /// signal la réveille. L'arrêt l'écourte ; un essai pressé la coupe, et la série repart de sa
    /// plus courte pause ; sinon la suivante double.
    pub fn patienter(&mut self, signaux: &Signaux) {
        let (mut etat, _) = (signaux.reveil)
            .wait_timeout_while(signaux.lire(), self.pause, |e| !e.arret && !e.presse)
            .unwrap_or_else(PoisonError::into_inner);
        if !etat.arret && std::mem::take(&mut etat.presse) {
            self.pause = PAUSE_MIN;
            return;
        }
        self.pause = (self.pause * 2).min(PAUSE_MAX);
    }
}

/// **Le pouls d'une connexion** : quand l'éprouver, quand la dire morte.
pub struct Battement {
    dernier_ping: Instant,
    pong_attendu: Option<Instant>,
}

impl Default for Battement {
    fn default() -> Self {
        Self {
            dernier_ping: Instant::now(),
            pong_attendu: None,
        }
    }
}

impl Battement {
    /// Un tour : `Err(muet)` si le pong n'est pas revenu à temps, l'erreur du canal si le ping ne
    /// part pas. `presse` éprouve la connexion tout de suite.
    pub fn battre(
        &mut self,
        canal: &mut dyn Canal,
        presse: bool,
        muet: &str,
    ) -> Result<(), String> {
        if self.pong_attendu.is_some_and(|t| t.elapsed() > PONG_MAX) {
            return Err(muet.into());
        }
        if self.pong_attendu.is_none() && (presse || self.dernier_ping.elapsed() > PING) {
            canal.envoyer("ping")?;
            self.dernier_ping = Instant::now();
            self.pong_attendu = Some(self.dernier_ping);
        }
        Ok(())
    }

    /// `m` est-il le pong ? Alors la connexion vit, et il n'est rien d'autre.
    pub fn pong(&mut self, m: &str) -> bool {
        let pong = m == "pong";
        if pong {
            self.pong_attendu = None;
        }
        pong
    }
}

#[cfg(test)]
#[path = "relance_tests.rs"]
mod tests;
