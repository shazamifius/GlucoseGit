//! **COULEUR-1 — colorer la sélection** (fiche 98) : une teinte du nuancier, ou la couleur par
//! défaut, sur chaque texte, post-it, membrane et dossier choisi — en un geste. La barre de couleur
//! ([`crate::ui::couleurs`]), la palette et le clavier y passent tous : c'est la commande
//! `couleur.<teinte>`.

use crate::app::GlucoseApp;
use crate::params::{Pointer, ScreenFrame};
use crate::ui::couleurs::{couvre, layout_barre_de_couleur, roue_sous, teinte, teinte_sous};
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::store::Entourage;

impl GlucoseApp {
    /// Pose la teinte de rang `rang` du nuancier — ou rend la couleur par défaut (`None`) — sur
    /// tout ce qui est choisi et se colore, en **un** geste. Rend `false` si rien ne s'y prête.
    pub(crate) fn colorer_la_selection(&mut self, rang: Option<u8>) -> bool {
        let couleur = match rang {
            Some(r) => match teinte(r) {
                Some(hex) => Some(hex),
                None => return false,
            },
            None => None,
        };
        if self.store.couleurs_choisies().is_empty() {
            return false;
        }
        self.store.begin_live_edit();
        self.store.colorer_la_selection(couleur);
        self.store.end_live_edit();
        self.sonder();
        true
    }

    /// **CONTOUR-1 — donne ce contour, ou ce halo, aux textes choisis**, en un geste. `false` si tous l'ont déjà.
    pub(crate) fn entourer_la_selection(&mut self, voulu: Entourage) -> bool {
        if !self.store.peut_entourer(voulu) {
            return false;
        }
        if self.le_premier_contour_partage() {
            let question = Question {
                titre: "Le premier contour de ce document".into(),
                texte: "Les appareils d'avant la 55 n'ouvriront plus ce document.".into(),
                choix: vec![
                    ("Poser".into(), Reponse::Oui),
                    ("Annuler".into(), Reponse::Annuler),
                ],
                focus: 1,
                ..Default::default()
            };
            self.demander(question, Suite::PremierContour(voulu));
            return true;
        }
        self.entourer(voulu)
    }

    /// Le canevas se partage, et rien n'y empêche encore un vieux Glucose de le lire. Retiré, le contour redevient le premier : on
    /// redemande, et rien n'est à retenir.
    fn le_premier_contour_partage(&self) -> bool {
        let partage = self.store.partage.is_some() || self.salle_du_document().is_some();
        partage && self.store.sans_un_contour()
    }

    /// Entoure ce qui est choisi, en un geste.
    pub(crate) fn entourer(&mut self, voulu: Entourage) -> bool {
        self.store.begin_live_edit();
        self.store.entourer_la_selection(voulu);
        self.store.end_live_edit();
        self.sonder();
        true
    }

    /// **La barre de couleur** : elle prend tout ce qui tombe sur elle, comme ses voisines.
    pub fn click_barre_de_couleur(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        // Pendant l'édition des ancres, c'est son panneau qui parle (FLECHE-4).
        if self.ui.ancrage.is_some() {
            return false;
        }
        let Some(barre) = layout_barre_de_couleur(
            &self.store,
            &self.renderer.typography,
            self.ui.ecran_visible((screen.width, screen.height)),
            screen.scale,
        ) else {
            return false;
        };
        if !couvre(&barre, pointer.x, pointer.y) {
            return false;
        }
        if let Some(rang) = teinte_sous(&barre, pointer.x, pointer.y) {
            self.colorer_la_selection(rang);
        } else if roue_sous(&barre, pointer.x, pointer.y) {
            self.ouvrir_la_roue();
        } else if let Some(voulu) = barre.contour_sous(pointer.x, pointer.y) {
            self.entourer_la_selection(voulu);
        }
        true
    }
}

#[cfg(test)]
mod tests;
