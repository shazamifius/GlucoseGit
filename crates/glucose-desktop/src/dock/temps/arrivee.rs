//! **Ce qui s'est fait avant qu'on arrive** dans le canevas d'un autre : ses gestes portent ici l'heure où on les a reçus. La
//! Time Machine ne la donne donc pas pour la leur.

use super::{il_y_a, TempsUi};

impl TempsUi {
    /// L'état après `k` gestes était déjà là quand on est arrivé.
    pub(super) fn d_avant_l_arrivee(&self, k: usize) -> bool {
        let fait = k.checked_sub(1).and_then(|rang| self.gestes.get(rang));
        (self.arrivee).is_some_and(|arrivee| fait.is_none_or(|instant| *instant <= arrivee))
    }

    /// De quand est l'état qu'on regarde.
    pub(super) fn de_quand(&self) -> String {
        match self.point() {
            k if self.d_avant_l_arrivee(k) => "avant ton arrivée".to_string(),
            0 => "au début".to_string(),
            k => il_y_a(self.maintenant, self.gestes[k - 1]),
        }
    }
}

/// « · avant ton arrivée, le 12/12/2026 », à la suite de qui a fait un geste.
pub(super) fn avant_ton_arrivee(jour: i64) -> String {
    let date = crate::plateforme::heure::date_locale(jour.unsigned_abs() / 1000);
    let le = date.map_or_else(String::new, |d| format!(", le {d}"));
    format!(" · avant ton arrivée{le}")
}

#[cfg(test)]
#[path = "arrivee_tests.rs"]
mod tests;
