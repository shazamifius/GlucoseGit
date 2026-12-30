//! **Ce que le réseau a fait manquer se refait quand il revient** (🐞 490).
//!
//! Glucose lancé sans réseau disait « mise à jour : pas de réseau » dans la barre du haut, et le disait encore une fois le
//! réseau revenu ; son journal technique attendait le lancement suivant. Ici, une seule règle pour les deux : **ce qui a
//! échoué faute de réseau, commencé avant le dernier moment où il a pu revenir, se refait** — une fois, en silence.
//!
//! Glucose n'interroge pas le système. Un lien qui se relie prouve que le réseau est là ; Glucose qui revient devant dit
//! seulement qu'il a pu revenir.

use super::GlucoseApp;
use crate::agents::publique::lien::EtatDuLien;
use crate::mise_a_jour::cycle::ENTRE_DEUX_RETOURS;
use std::time::Instant;

/// Le dernier moment où le réseau a pu revenir, et si un lien nous relie.
#[derive(Debug, Default)]
pub struct Reseau {
    retour: Option<Instant>,
    relie: bool,
}

impl Reseau {
    /// Le réseau a pu revenir : maintenant.
    pub fn a_pu_revenir(&mut self) {
        self.retour = Some(Instant::now());
    }

    /// **La fenêtre d'un ordinateur repasse devant** : on y revient cent fois par jour, elle ne compte donc qu'une fois par
    /// heure, comme la veille des mises à jour ([`ENTRE_DEUX_RETOURS`]).
    pub fn revenir_devant(&mut self) {
        if (self.retour).is_none_or(|t| t.elapsed() >= ENTRE_DEUX_RETOURS) {
            self.a_pu_revenir();
        }
    }

    /// Un lien nous relie-t-il ? **Seul le passage compte** : un lien qui tient ne prouve aucun retour.
    fn suivre(&mut self, relie: bool) {
        if relie && !self.relie {
            self.a_pu_revenir();
        }
        self.relie = relie;
    }
}

impl GlucoseApp {
    /// Suit le lien du canevas partagé et celui de la porte aux IA.
    pub(super) fn suivre_le_reseau(&mut self) {
        let agents = &self.lancement.agents;
        let partage = agents.partage.as_ref().map(|cp| cp.lien.etat());
        let porte = agents.publique.as_ref().map(|l| l.etat());
        let relie = [partage, porte].contains(&Some(EtatDuLien::Relie));
        self.lancement.reseau.suivre(relie);
    }

    /// À chaque tour de la boucle : un échec qui arrive après le retour du réseau, mais parti avant, se refait aussi.
    pub(super) fn refaire_ce_que_le_reseau_a_manque(&mut self) {
        let Some(retour) = self.lancement.reseau.retour else {
            return;
        };
        if let Some(veille) = &self.lancement.mise_a_jour {
            veille.refaire_si_manquee(retour);
        }
        self.lancement.telemetrie.refaire(retour);
    }
}

#[cfg(test)]
mod tests;
