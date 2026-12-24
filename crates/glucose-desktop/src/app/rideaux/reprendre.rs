//! **Reprendre son rideau se demande, et se fait quand la salle a répondu** (`store/reprendre.rs`). Ici : la demande, l'attente
//! qui se dit au-delà d'une seconde, et la fin.

use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::store::{Ouverture, Retenue};
use std::time::{Duration, Instant};

/// Relié, la salle répond d'ordinaire bien avant : en dessous, dire qu'on attend ne ferait que clignoter.
const PATIENCE: Duration = Duration::from_secs(1);

/// Ce que lit qui a repris son rideau.
const REPRIS: &str = "Les autres ne voient plus ton rideau. Ce que tu y écris désormais reste chez toi. Ce qu'ils en avaient \
                      reçu, ils ont pu le garder.";

/// Loin de la salle.
const PLUS_TARD: &str = "Ton rideau sera repris quand tu seras reconnecté. D'ici là, les autres le voient encore, et tu ne \
                         peux pas y écrire. Ctrl+Z retire ta demande.";

/// Relié, et la salle tarde.
const IL_ATTEND: &str = "Ton rideau attend la réponse du canevas partagé. D'ici là, les autres le voient encore, et tu ne \
                         peux pas y écrire.";

/// Une reprise demandée d'ici, que la salle n'a pas encore rendue.
pub(crate) struct Attendue {
    tableau: String,
    depuis: Instant,
    dite: bool,
}

/// Ce que ce tour de boucle apprend des reprises attendues.
#[derive(Default)]
pub(super) struct Suivies {
    /// Combien se sont faites : elles ont leur phrase, et ne se comptent pas parmi les rideaux refermés.
    pub(super) faites: usize,
    pub(super) phrase: Option<&'static str>,
}

impl GlucoseApp {
    /// **La salle répond-elle** : le noyau n'ouvre et ne reprend un rideau que relié.
    fn dire_au_rideau_si_l_on_est_relie(&mut self) {
        use crate::agents::publique::lien::EtatDuLien;
        let partage = self.lancement.agents.partage.as_ref();
        let relie =
            partage.is_some_and(|cp| !cp.entree.attend() && cp.lien.etat() == EtatDuLien::Relie);
        self.store.relier_a_la_salle(relie);
    }

    /// Demande la reprise de ce rideau, ou la retire.
    pub(super) fn reprendre_mon_rideau(&mut self, tableau: &str) {
        self.store.reprendre_mon_rideau(tableau);
        self.retenir_mes_rideaux();
    }

    /// **La languette d'un rideau dont la reprise attend** : la laisser faire, ou y renoncer.
    pub(super) fn demander_si_la_reprise_tient(&mut self, tableau: String) {
        let question = Question {
            titre: "Ton rideau attend d'être repris".into(),
            texte: "Les autres le voient encore, et tu ne peux pas y écrire. Il se fermera dès que le canevas partagé aura \
                    répondu."
                .into(),
            choix: vec![
                ("Le reprendre".into(), Reponse::Annuler),
                ("Le laisser ouvert".into(), Reponse::Oui),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::RenoncerALaReprise(tableau));
    }

    /// Sa réponse. La salle a pu répondre pendant la question : le rideau est alors fermé, et le reste.
    pub(crate) fn renoncer_a_la_reprise(&mut self, tableau: &str, oui: bool) {
        if oui && self.store.reprise_demandee(tableau) {
            self.reprendre_mon_rideau(tableau);
            if self.store.reprise_demandee(tableau) {
                self.store.rideau_retenu = Some(Retenue::RepriseDemandee);
            }
        }
        self.sonder();
    }

    /// **Où en sont les reprises demandées d'ici**, par la languette, par `Ctrl+Z` ou avant que Glucose se ferme.
    pub(super) fn suivre_les_reprises(&mut self) -> Suivies {
        let mut suivies = Suivies::default();
        let relie = self.store.partage.as_ref().is_some_and(|p| p.relie());
        let store = &self.store;
        let attendues = &mut self.lancement.agents.reprises;
        for r in &store.reprises {
            if attendues.iter().all(|a| a.tableau != *r) {
                attendues.push(Attendue {
                    tableau: r.clone(),
                    depuis: Instant::now(),
                    dite: false,
                });
            }
        }
        attendues.retain_mut(|a| {
            if store.reprise_demandee(&a.tableau) {
                if !a.dite && (!relie || a.depuis.elapsed() >= PATIENCE) {
                    a.dite = true;
                    suivies.phrase = Some(if relie { IL_ATTEND } else { PLUS_TARD });
                }
                return true;
            }
            if store.mon_rideau(&a.tableau) != Some(Ouverture::Montre) {
                suivies.faites += 1;
                suivies.phrase = Some(REPRIS);
            }
            false
        });
        suivies
    }

    /// Dans combien de temps une reprise qui attend devra se dire.
    pub(crate) fn attente_d_une_reprise(&mut self) -> Option<u64> {
        let muettes = (self.lancement.agents.reprises.iter()).filter(|a| !a.dite);
        let reste = |a: &Attendue| PATIENCE.saturating_sub(a.depuis.elapsed());
        let reste = muettes.map(reste).min()?;
        Some(u64::try_from(reste.as_millis()).map_or(u64::MAX, |ms| ms + 1))
    }

    /// Ce que cet appareil retient de ses rideaux s'écrit dès que cela change.
    pub(crate) fn suivre_mes_rideaux(&mut self) {
        self.dire_au_rideau_si_l_on_est_relie();
        self.retenir_mes_rideaux();
    }

    /// **La bande montrait un rideau sous un nom qu'il n'a plus** : elle le montre encore, sous celui d'aujourd'hui.
    pub(super) fn garder_les_rideaux_choisis(&mut self) {
        for choisi in self.ui.rideaux_choisis.values_mut() {
            if self.store.board(choisi).is_some() {
                continue;
            }
            if let Some(neuf) = self.store.nom_d_aujourd_hui(choisi) {
                *choisi = neuf;
                // La bande a pu se faire entre-temps, sans lui.
                self.ui.rideaux_vus = None;
            }
        }
    }
}

#[cfg(test)]
#[path = "reprendre_tests.rs"]
mod tests;
