//! **Une adresse à qui l'utilisateur a dit non ne rouvre plus la question d'elle-même** (fiche 568).
//!
//! # TUES-1 — un refus tient jusqu'à ce que Glucose se ferme
//!
//! « Refuser », ou « Plus tard » : la même adresse peut redemander cent fois, aucune question ne s'ouvre. Chaque
//! demande reçoit un refus ordinaire, et se compte dans une rangée de « Les IA qui ont ta porte ». La toucher rend
//! à l'adresse le droit de demander, et rien d'autre : l'accord passe toujours par la question et son code.
//!
//! Une IA qui a d'autres documents et à qui l'on refuse celui-ci (ACCES-6) se tait pour lui seul : ailleurs, elle peut
//! encore demander.
//!
//! C'est l'adresse qui se tait, pas l'identité que l'IA se donne : elle en changerait à chaque inscription. La porte
//! fermée puis rouverte n'y change rien : la mémoire est à Glucose, pas au guichet.

use crate::agents::publique::oauth::Issue;
use crate::app::GlucoseApp;
use std::sync::PoisonError;

/// Une adresse qui se tait, et combien de fois elle a redemandé depuis.
struct Tue {
    hote: String,
    redemandes: u32,
}

/// Les adresses qui ne posent plus de question.
#[derive(Default)]
pub(crate) struct Tues {
    adresses: Vec<Tue>,
    /// Une adresse, et le document qu'on lui a refusé.
    ici: Vec<(String, Option<String>)>,
}

/// « meta.ai. » et « meta.ai » mènent au même serveur.
fn la_meme(hote: &str) -> &str {
    hote.trim_end_matches('.')
}

impl Tues {
    fn rang(&self, hote: &str) -> Option<usize> {
        (self.adresses.iter()).position(|t| t.hote == la_meme(hote))
    }

    pub(super) fn taire(&mut self, hote: &str) {
        if self.rang(hote).is_none() {
            self.adresses.push(Tue {
                hote: la_meme(hote).to_string(),
                redemandes: 0,
            });
        }
    }

    pub(super) fn se_tait(&self, hote: &str) -> bool {
        self.rang(hote).is_some()
    }

    pub(super) fn laisser_demander(&mut self, hote: &str) {
        self.adresses.retain(|t| t.hote != la_meme(hote));
    }

    pub(super) fn taire_ici(&mut self, hote: &str, document: Option<String>) {
        if !self.se_tait_ici(hote, document.as_deref()) {
            self.ici.push((la_meme(hote).to_string(), document));
        }
    }

    pub(super) fn se_tait_ici(&self, hote: &str, document: Option<&str>) -> bool {
        (self.ici.iter()).any(|(h, d)| h == la_meme(hote) && d.as_deref() == document)
    }

    pub(super) fn laisser_demander_ici(&mut self, hote: &str, document: Option<&str>) {
        (self.ici).retain(|(h, d)| h != la_meme(hote) || d.as_deref() != document);
    }

    /// Le document change de fichier : son refus le suit.
    pub(super) fn suivre(&mut self, avant: &str, apres: &str) {
        for (_, d) in &mut self.ici {
            if d.as_deref() == Some(avant) {
                *d = Some(apres.to_string());
            }
        }
    }

    /// Celles qui ont redemandé, et combien de fois : les autres n'ont rien à dire.
    pub(super) fn insistantes(&self) -> impl Iterator<Item = (&str, u32)> {
        let toutes = self
            .adresses
            .iter()
            .map(|t| (t.hote.as_str(), t.redemandes));
        toutes.filter(|(_, fois)| *fois > 0)
    }
}

/// Ce que dit sa rangée.
pub(super) fn a_redemande(fois: u32) -> String {
    match fois {
        1 => "a redemandé une fois".into(),
        n => format!("a redemandé {n} fois"),
    }
}

impl GlucoseApp {
    /// **Les demandes d'une adresse qui se tait** se refusent dès qu'elles arrivent, même sous une question ouverte.
    pub(super) fn refuser_celles_qui_se_taisent(&mut self) {
        for guichet in self.guichets() {
            let tues = &mut self.lancement.agents.acces.tues;
            let mut g = guichet.lock().unwrap_or_else(PoisonError::into_inner);
            for a in &mut g.autorisations {
                if a.posee || a.issue != Issue::Attente {
                    continue;
                }
                if let Some(rang) = tues.rang(&a.client.hote) {
                    a.issue = Issue::Refusee;
                    let tue = &mut tues.adresses[rang];
                    tue.redemandes = tue.redemandes.saturating_add(1);
                }
            }
        }
    }
}
