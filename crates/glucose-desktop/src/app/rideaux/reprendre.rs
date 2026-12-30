//! **Reprendre son rideau se demande, et se fait quand la salle a répondu** (`store/reprendre.rs`). Ici : l'attente, qui se
//! dit au-delà d'une seconde, et la fin.

use crate::app::GlucoseApp;
use glucose_core::store::Ouverture;
use std::time::{Duration, Instant};

/// Relié, la salle répond d'ordinaire bien avant : en dessous, dire qu'on attend ne ferait que clignoter.
pub(crate) const PATIENCE: Duration = Duration::from_secs(1);

/// Ce que lit qui a repris son rideau, et peut changer les codes : la salle garde les gestes passés, qui arrive plus tard les relit.
const REPRIS: &str = "Les autres ne voient plus ton rideau. Ce que tu y écris désormais reste chez toi. Ce qu'ils en avaient \
                      reçu, ils ont pu le garder. Pour que ceux qui arriveront plus tard n'en aient rien : Collaborer, puis \
                      « Changer les codes ».";

/// La même, chez qui ne gère pas les codes.
const REPRIS_SANS_LES_CODES: &str = "Les autres ne voient plus ton rideau. Ce que tu y écris désormais reste chez toi. Ce \
                                     qu'ils en avaient reçu, ils ont pu le garder. Ceux qui arriveront plus tard peuvent \
                                     encore le relire, sauf si l'administrateur change les codes.";

/// Le réseau tombe pendant qu'elle est en route : la salle l'a peut-être reçue.
const SANS_REPONSE: &str = "Pas de réponse du canevas partagé : ton rideau est peut-être encore ouvert aux autres. Vérifie une \
                            fois reconnecté.";

/// La salle a répondu, sans elle : perdue en route, ou refusée.
const PAS_REPRIS: &str = "Ton rideau n'a pas été repris : les autres le voient encore. Recommence.";

/// Relié, et la salle tarde.
const IL_ATTEND: &str = "Ton rideau attend la réponse du canevas partagé. D'ici là, les autres le voient encore, et tu ne \
                         peux pas y écrire.";

/// Une reprise demandée d'ici, que la salle n'a pas encore rendue.
pub(crate) struct Attendue {
    tableau: String,
    depuis: Instant,
    /// Ce qui s'en est dit en dernier.
    dite: Option<&'static str>,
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

    /// **Où en sont les reprises en route**, demandées par la languette ou par `Ctrl+Z`. Chaque fin a sa phrase, et rien n'est dit
    /// fermé que le document ne montre fermé.
    pub(super) fn suivre_les_reprises(&mut self) -> Suivies {
        let mut suivies = Suivies::default();
        let relie = self.store.partage.as_ref().is_some_and(|p| p.relie());
        let repris = match self.peut_changer_les_codes() {
            true => REPRIS,
            false => REPRIS_SANS_LES_CODES,
        };
        let store = &self.store;
        let en_route = store.reprises_en_route();
        let attendues = &mut self.lancement.agents.reprises;
        for r in &en_route {
            if attendues.iter().all(|a| a.tableau != *r) {
                attendues.push(Attendue {
                    tableau: r.clone(),
                    depuis: Instant::now(),
                    dite: None,
                });
            }
        }
        attendues.retain_mut(|a| {
            if en_route.contains(&a.tableau) {
                let phrase = match relie {
                    false => Some(SANS_REPONSE),
                    true => (a.depuis.elapsed() >= PATIENCE).then_some(IL_ATTEND),
                };
                if phrase.is_some() && a.dite != phrase {
                    a.dite = phrase;
                    suivies.phrase = phrase;
                }
                return true;
            }
            let ferme = (store.nom_d_aujourd_hui(&a.tableau))
                .is_some_and(|neuf| store.mon_rideau(&neuf) == Some(Ouverture::MoiSeul));
            if ferme {
                suivies.faites += 1;
                suivies.phrase = Some(repris);
            } else if store.mon_rideau(&a.tableau) == Some(Ouverture::Montre) {
                let perdue = if relie { PAS_REPRIS } else { SANS_REPONSE };
                if a.dite != Some(perdue) {
                    suivies.phrase = Some(perdue);
                }
            }
            false
        });
        suivies
    }

    /// Dans combien de temps une reprise qui attend devra se dire.
    pub(crate) fn attente_d_une_reprise(&mut self) -> Option<u64> {
        let muettes = (self.lancement.agents.reprises.iter()).filter(|a| a.dite.is_none());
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
        let mut suivi = false;
        for choisi in self.ui.rideaux_choisis.values_mut() {
            if self.store.board(choisi).is_some() {
                continue;
            }
            if let Some(neuf) = self.store.nom_d_aujourd_hui(choisi) {
                *choisi = neuf;
                suivi = true;
            }
        }
        if suivi {
            // La bande a pu se faire entre-temps, sans lui.
            crate::ui::rideaux::redecider(&mut self.ui);
        }
    }
}

#[cfg(test)]
#[path = "reprendre_tests.rs"]
mod tests;
