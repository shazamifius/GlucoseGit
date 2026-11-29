//! **Arrêter un export** (fiche 208 ; fiche 207 § 4). Aux originaux, une image peut devenir
//! très grande ; à 100 %, un très grand tableau aussi — et rien ne l'arrêtait : « Un export est
//! déjà en cours », disait le seul toast qu'on obtenait en redemandant.
//!
//! **Redemander, c'est là qu'on le cherche** : « Exporter… », « Exporter en planches… », leur
//! raccourci, la palette, le menu — pendant un export, chacun demande s'il faut l'arrêter, son
//! avancée dite. Aucune commande de plus, aucun bouton qui n'existe que le temps d'un export.
//! « Continuer » est en évidence : arrêter perd le travail fait, Entrée ne le fait pas par
//! mégarde (le motif de dialogue du W3C, comme « Supprimer »).
//!
//! **Arrêter, c'est lâcher l'export** : son récepteur tombe avec lui, et le fil s'arrête de
//! lui-même à sa prochaine bande ([`super::lancer_le_travail`]). Rien de commencé ne s'écrit ;
//! des planches en images gardent celles qui étaient finies.

use crate::app::GlucoseApp;
use crate::ui::question::{Question, Reponse, Suite};

impl GlucoseApp {
    /// **Un export est-il déjà en cours ?** Alors on demande s'il faut l'arrêter — un seul à la
    /// fois, une image ou des planches.
    pub(crate) fn un_export_attend(&mut self) -> bool {
        let Some(export) = self.attentes.export.as_ref() else {
            return false;
        };
        let question = Question {
            titre: "Un export est en cours".into(),
            texte: format!(
                "« {} », {} écrit. L'arrêter ? Ce qui est commencé ne s'écrira pas.",
                export.nom(),
                export.avancee()
            ),
            choix: vec![
                ("Arrêter l'export".into(), Reponse::Oui),
                ("Continuer".into(), Reponse::Annuler),
            ],
            focus: 1,
            ..Default::default()
        };
        self.demander(question, Suite::ArreterLExport);
        true
    }

    /// **La réponse** : l'export lâché, son fil s'arrête seul.
    pub(crate) fn arreter_l_export(&mut self, reponse: Reponse) {
        if reponse == Reponse::Oui && self.attentes.export.take().is_some() {
            self.ui.show_toast("Export arrêté");
        }
    }
}

#[cfg(test)]
mod tests;
