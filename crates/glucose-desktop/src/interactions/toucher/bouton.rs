//! **Un doigt qui tient une icône sans mot apprend son nom** (NOM-DOIGT-1, fiche 600). La souris l'apprend en s'arrêtant ; au
//! doigt il n'y a pas de survol, et une barre serrée ne montrait plus que des dessins.
//!
//! **L'icône attend donc le lever** : levé, elle fait ce qu'elle dit ; tenu le temps d'un appui long, elle dit son nom et ne fait
//! rien ; parti ailleurs, ou pris par le système (le geste retour part du même bord), rien. Le nom reste à lire une fois le doigt
//! levé, jusqu'au toucher suivant : tant qu'il tient, il le cache. Un bouton qui porte son mot répond dès l'appui.

use super::Appui;
use crate::app::GlucoseApp;
use crate::params::Pointer;
use crate::ui::nom_du_bouton::muet_sous;
use std::time::Instant;
use winit::event::TouchPhase;

/// Le doigt posé sur une icône.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tenu {
    id: u64,
    depart: (f64, f64),
    /// Levé maintenant, il presse l'icône.
    presse: bool,
}

impl GlucoseApp {
    /// Rend `true` si cet événement est à l'icône tenue.
    pub(super) fn tenir_un_bouton(&mut self, id: u64, phase: TouchPhase, ici: (f64, f64)) -> bool {
        let Some(t) = self.toucher.sur_un_bouton else {
            return phase == TouchPhase::Started && self.commencer_a_tenir(id, ici);
        };
        if t.id != id {
            // Un autre doigt se pose : ce n'est plus un toucher.
            self.ne_plus_presser(t);
            return false;
        }
        match phase {
            TouchPhase::Started => {}
            TouchPhase::Moved => {
                let loin = (ici.0 - t.depart.0).hypot(ici.1 - t.depart.1) > self.tremblement();
                if loin {
                    self.ne_plus_presser(t);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.ne_plus_presser(t);
                self.toucher.sur_un_bouton = None;
                if t.presse && phase == TouchPhase::Ended {
                    self.poser_un_doigt(id, t.depart);
                    self.lever_un_doigt(id);
                }
            }
        }
        true
    }

    /// Un doigt seul, sur une icône muette.
    fn commencer_a_tenir(&mut self, id: u64, ici: (f64, f64)) -> bool {
        if self.un_doigt_est_pose() || self.icone_sous(ici).is_none() {
            return false;
        }
        self.taire_le_nom_du_bouton();
        self.toucher.sur_un_bouton = Some(Tenu {
            id,
            depart: ici,
            presse: true,
        });
        self.toucher.appui = Some(Appui {
            depart: ici,
            echeance: Instant::now() + crate::plateforme::doigt::appui_long(),
        });
        true
    }

    fn icone_sous(&self, (x, y): (f64, f64)) -> Option<crate::ui::boutons::TopbarButtonDef> {
        let barre = (self.taille_de_la_fenetre().0, self.store.nombre_d_images());
        let p = Pointer {
            x: x as f32,
            y: y as f32,
        };
        muet_sous(&self.ui, &self.renderer.typography, barre, p)
    }

    /// Le doigt reste à l'icône, mais le lever ne fera rien.
    fn ne_plus_presser(&mut self, t: Tenu) {
        if t.presse {
            self.toucher.appui = None;
            self.toucher.sur_un_bouton = Some(Tenu { presse: false, ..t });
        }
    }

    /// L'appui long a pris. Rend `true` s'il tenait une icône : elle dit son nom.
    pub(super) fn nommer_le_bouton_tenu(&mut self) -> bool {
        let Some(t) = self.toucher.sur_un_bouton.filter(|t| t.presse) else {
            return false;
        };
        self.ne_plus_presser(t);
        if let Some(b) = self.icone_sous(t.depart) {
            self.ui.nom_du_bouton.dire(&b);
            self.sonder();
        }
        true
    }
}

#[cfg(test)]
mod tests;
