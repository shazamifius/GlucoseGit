//! **Qui, parmi les IA d'internet, a un accès** (🐞 693). Elles entrent par deux portes : celle de cet appareil, et celle du document
//! partagé. Chaque écran ne demandait qu'à la première, et disait « aucune » pendant qu'une IA travaillait par la seconde. Tout ce qui le
//! dit à l'écran le lit ici.

use super::canevas::ias::Ia;
use super::une_ligne_par_ia;
use crate::app::GlucoseApp;

impl GlucoseApp {
    /// Une IA d'internet peut-elle entrer, par l'une ou l'autre ?
    pub(crate) fn une_ia_peut_entrer(&self) -> bool {
        self.lancement.agents.publique.is_some() || self.le_canevas_a_des_ia()
    }

    /// Celles du document partagé, une ligne chacune ; vide s'il n'y en a pas.
    pub(super) fn celles_du_document(&self) -> String {
        let la = self.les_ia_du_canevas();
        if la.is_empty() {
            return String::new();
        }
        let lignes: Vec<String> = la
            .iter()
            .map(|ia| format!("• {}", Ia::signature(ia)))
            .collect();
        format!(
            "Par le document partagé, et chacun de ceux qui l'administrent peut la reprendre dans « L'accès des IA à ce document » :\n{}",
            lignes.join("\n")
        )
    }

    /// Toutes, en mots.
    pub(crate) fn qui_a_la_porte(&self) -> String {
        let ici = self.les_ia_de_la_porte().unwrap_or_default();
        let du_document = self.celles_du_document();
        let ici = match ici.is_empty() {
            true => String::new(),
            false => format!("Ont un accès :\n{}", une_ligne_par_ia(&ici)),
        };
        match (ici.is_empty(), du_document.is_empty()) {
            (true, true) => "Aucune IA n'a encore d'accès.".into(),
            (false, false) => format!("{ici}\n\n{du_document}"),
            _ => ici + &du_document,
        }
    }
}
