//! **Ce qui s'est fait avant qu'on arrive** dans le canevas d'un autre : ses gestes portent ici l'heure où on les a reçus. La
//! Time Machine ne la donne donc pas pour la leur.

use super::{il_y_a, TempsUi};
use crate::app::collaborer::reprise::absence::Absence;

impl TempsUi {
    /// L'état après `k` gestes était déjà là quand on est arrivé.
    pub(super) fn d_avant_l_arrivee(&self, k: usize) -> bool {
        let fait = k.checked_sub(1).and_then(|rang| self.gestes.get(rang));
        (self.arrivee).is_some_and(|arrivee| fait.is_none_or(|instant| *instant <= arrivee))
    }

    /// L'absence pendant laquelle le geste de ce rang s'est fait.
    pub(super) fn absence_de(&self, rang: usize) -> Option<&Absence> {
        self.absences.iter().find(|a| a.contient(rang))
    }

    /// De quand est l'état qu'on regarde.
    pub(super) fn de_quand(&self) -> String {
        match self.point() {
            k if self.d_avant_l_arrivee(k) => "avant ton arrivée".to_string(),
            0 => "au début".to_string(),
            k if self.absence_de(k - 1).is_some() => "pendant ton absence".to_string(),
            // Le disque plein, l'histoire ne se relit plus : la place se dit sans son heure.
            k => (self.gestes.get(k - 1)).map_or_else(
                || format!("geste {k}"),
                |fait| il_y_a(self.maintenant, *fait),
            ),
        }
    }
}

/// « · avant ton arrivée, le 12/12/2026 », à la suite de qui a fait un geste.
pub(super) fn avant_ton_arrivee(jour: i64) -> String {
    let date = crate::plateforme::heure::date_locale(jour.unsigned_abs() / 1000);
    let le = date.map_or_else(String::new, |d| format!(", le {d}"));
    format!(" · avant ton arrivée{le}")
}

/// « · pendant ton absence, entre le 26/12/2026 23:10 et le 27/12/2026 08:05 ».
pub(super) fn pendant_ton_absence(absence: &Absence) -> String {
    format!(" · pendant ton absence, {}", absence.entre())
}

#[cfg(test)]
#[path = "arrivee_tests.rs"]
mod tests;
