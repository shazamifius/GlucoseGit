//! **Un essai qui ne montrerait rien le dit** (fiche 723), à la place de sa phrase : on l'allume, on ferme, et rien n'a changé. On
//! croirait qu'il est cassé.

use crate::app::GlucoseApp;
use crate::essais::Essai;
use crate::renderer::essais::{a_une_couleur_choisie, un_texte_a_des_couleurs};

impl GlucoseApp {
    /// Ce qui lui manque pour paraître sur ce tableau ; rien, s'il a de quoi.
    pub(super) fn pour_paraitre(&self, essai: Essai) -> Option<&'static str> {
        let tableau = self.store.active_board()?;
        let r = &self.renderer;
        match essai {
            Essai::Franche | Essai::Lampe => {
                let choisie =
                    (tableau.annotations_avec_rang()).any(|(_, a)| a_une_couleur_choisie(a));
                (!choisie).then_some("Choisis d'abord une couleur à un texte.")
            }
            Essai::Couleurs => {
                let dites = un_texte_a_des_couleurs(tableau, (&r.domain_tints, &r.sens_des_textes));
                (!dites).then_some("Donne d'abord une couleur à une membrane, ou à un texte.")
            }
            // On ne le sait qu'une fois l'histoire lue : elle ne se lit qu'allumé.
            Essai::Feuille => {
                let lue = self.ui.essais.a(essai) && self.attentes.feuille.lue();
                let traces = &self.attentes.feuille.traces;
                let vide = lue && !traces.iter().any(|t| t.tableau == tableau.id);
                vide.then_some("Aucun texte effacé ici n'est resté assez longtemps.")
            }
            Essai::Fenetre | Essai::Papier => None,
        }
    }
}
