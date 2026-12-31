//! **Le retour s'annonce avant de figer l'image** (fiche 582). Rejoindre la salle tient l'écran immobile : un instant ici, des
//! secondes sur un appareil lent après un mois. Sans un mot, on ferme Glucose, et tout recommence à l'ouverture suivante.
//!
//! La salle a tout donné : le message se pose, un fil la relit (`relire.rs`), une image le dessine, et seulement alors le retour se
//! fait. Il part avec lui.

use super::Retour;
use crate::app::collaborer::Entree;
use crate::app::GlucoseApp;
use crate::ui::Toast;
use std::time::{Duration, Instant};

/// Le message posé, et ce qu'il fait attendre.
pub struct Annonce {
    /// Jusqu'où la salle a tout donné.
    n: u64,
    depuis: Instant,
    message: String,
    /// Le message qu'il remplace : il revient après, s'il avait encore à dire.
    avant: Option<Toast>,
}

impl Annonce {
    /// Une fenêtre réduite ou cachée ne dessine rien : passé le temps d'un message, personne ne la regarde.
    pub(in crate::app::collaborer) const SANS_IMAGE: Duration =
        Duration::from_millis(Toast::DURATION_MS);

    #[cfg(test)]
    pub(in crate::app::collaborer) fn vieillir(&mut self, de: Duration) {
        self.depuis -= de;
    }

    /// Ce qui reste à attendre une image ; zéro quand elle est venue, ou ne viendra pas.
    fn reste(&self, toast: Option<&Toast>) -> Duration {
        match toast {
            Some(t) if t.message == self.message && t.montre_depuis.get().is_none() => {
                Self::SANS_IMAGE.saturating_sub(self.depuis.elapsed())
            }
            _ => Duration::ZERO,
        }
    }
}

/// « 38 953 » : les milliers se séparent.
fn en_milliers(n: usize) -> String {
    match n / 1000 {
        0 => n.to_string(),
        milliers => format!("{} {:03}", en_milliers(milliers), n % 1000),
    }
}

/// Ce que dit le message ; `None` : rien ne dit combien de gestes manquent.
fn phrase(combien: Option<usize>) -> String {
    let debut = match combien {
        Some(0) => "Tu reviens : aucun geste à reprendre".into(),
        Some(1) => "Tu reviens : un geste à reprendre".into(),
        Some(n) => format!("Tu reviens : {} gestes à reprendre", en_milliers(n)),
        None => "Tu reviens dans le document partagé".into(),
    };
    format!("{debut}. Ne ferme pas Glucose.")
}

impl GlucoseApp {
    /// **La salle a tout donné** : le retour s'annonce, ou se fait tout de suite quand aucune image ne peut venir.
    pub(in crate::app::collaborer) fn annoncer_puis_revenir(&mut self, n: u64) {
        let dessine = (self.presenter.as_ref()).is_some_and(|p| p.a_sa_surface());
        if dessine {
            self.annoncer_le_retour(n);
        }
        if self.attentes.annonce.is_none() {
            self.revenir_quand_la_salle_est_la(n);
        }
    }

    /// Pose le message, une fois. Une salle vide n'a rien à relire : rien ne s'annonce.
    pub(in crate::app::collaborer) fn annoncer_le_retour(&mut self, n: u64) {
        if let Some(annonce) = self.attentes.annonce.as_mut() {
            annonce.n = n;
            return;
        }
        let partage = self.lancement.agents.partage.as_ref();
        let Some(retour) = partage.and_then(|cp| cp.retour.as_ref()) else {
            return;
        };
        if retour.base.is_none() {
            return;
        }
        let message = phrase(self.combien_manquent(retour));
        let toast = Toast::pendant_un_travail(message.clone());
        self.attentes.annonce = Some(Annonce {
            n,
            depuis: Instant::now(),
            message,
            avant: self.ui.current_toast.replace(toast),
        });
        self.relire_la_salle();
        self.sonder();
    }

    fn combien_manquent(&self, retour: &Retour) -> Option<usize> {
        (retour.a_un_passe_commun()).then(|| self.ce_qui_manque(retour).manquees.len())
    }

    /// **Le message est à l'écran, et la salle relue** : il rend sa place, et le retour se fait. L'image suivante montre le canevas.
    pub(in crate::app::collaborer) fn revenir_une_fois_annonce(&mut self) {
        let reveil = self.lancement.reveil.clone();
        let partage = self.lancement.agents.partage.as_mut();
        if (partage.and_then(|cp| cp.retour.as_mut())).is_some_and(|r| !r.est_relue(reveil)) {
            return;
        }
        let attendu =
            (self.lancement.agents.partage.as_ref()).is_some_and(|cp| cp.entree == Entree::Revient);
        let toast = self.ui.current_toast.as_ref();
        let pret = |a: &&Annonce| !attendu || a.reste(toast).is_zero();
        let Some(n) = self.attentes.annonce.as_ref().filter(pret).map(|a| a.n) else {
            return;
        };
        self.retirer_l_annonce();
        if attendu {
            // Ce que les autres ont écrit pendant cette image est du retour aussi.
            let partage = self.lancement.agents.partage.as_ref();
            let retour = partage.and_then(|cp| cp.retour.as_ref());
            let dernier = retour.map_or(0, |r| r.dernier());
            self.revenir_quand_la_salle_est_la(n.max(dernier));
        }
    }

    /// Le message part, et ce qu'il recouvrait revient.
    pub(super) fn retirer_l_annonce(&mut self) {
        let Some(annonce) = self.attentes.annonce.take() else {
            return;
        };
        let toast = self.ui.current_toast.as_ref();
        if toast.is_some_and(|t| t.message == annonce.message) {
            self.ui.current_toast = annonce.avant;
            self.sonder();
        }
    }

    /// Le réveil : l'image demandée suffit ; sans elle, on repasse quand elle ne viendra plus. Le fil qui relit la salle réveille
    /// lui-même.
    pub(crate) fn attente_de_l_annonce(&mut self) -> Option<u64> {
        let annonce = self.attentes.annonce.as_ref()?;
        let partage = self.lancement.agents.partage.as_ref();
        if (partage.and_then(|cp| cp.retour.as_ref())).is_some_and(|r| r.se_relit()) {
            return None;
        }
        let reste = annonce.reste(self.ui.current_toast.as_ref());
        Some(reste.as_millis() as u64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annonce_582_le_message_dit_le_vrai_compte() {
        assert_eq!(
            phrase(Some(38_953)),
            "Tu reviens : 38 953 gestes à reprendre. Ne ferme pas Glucose."
        );
        assert!(phrase(Some(1_000_007)).contains(" 1 000 007 gestes"));
        assert!(phrase(Some(999)).contains(" 999 gestes"));
        assert!(phrase(Some(1)).contains(" un geste à"));
        assert!(phrase(Some(0)).contains(" aucun geste à"));
        assert!(!phrase(None).contains("geste"));
    }
}
