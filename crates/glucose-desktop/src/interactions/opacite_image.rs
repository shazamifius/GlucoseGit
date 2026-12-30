//! **L'opacité d'une image, au glisser** (fiche 216 ; PureRef 2.0, « Adjust image opacity » :
//! `Ctrl+Alt+Maj` et glisser à gauche ou à droite, <https://pureref.com/handbook/2.0/images/>).
//!
//! `Ctrl+Alt+Maj` + appui sur une image : elle, ou toute la sélection si elle en fait partie,
//! deviennent plus transparentes vers la gauche, plus opaques vers la droite. **Aucune vitesse à
//! choisir** : glisser de la largeur de l'image à l'écran parcourt toute l'opacité — l'image est
//! sa propre réglette, de près comme de loin. Chacune part de la sienne : leurs écarts restent
//! ([`glucose_core::store::Store::pousser_l_opacite`]). Un seul geste du document (un `Ctrl+Z`),
//! `Échap` l'abandonne ; « Rendre opaque », au menu, la remet.

use crate::app::GlucoseApp;
use glucose_core::hit_priority::PickKind;

/// Le geste tenu : d'où la main est partie, la largeur de l'image à l'écran, les opacités du départ.
#[derive(Debug, Clone)]
pub struct SessionOpacite {
    x_depart: f64,
    largeur: f64,
    departs: Vec<(String, u8)>,
    bougee: bool,
}

impl GlucoseApp {
    /// **`Ctrl+Alt+Maj` + appui sur une image** : ouvre le geste et rend `true`.
    pub(crate) fn commencer_l_opacite(&mut self, wx: f64, wy: f64) -> bool {
        let m = self.modifiers;
        let arme = self.geste_arme() == Some(super::geste_de_photo::GesteDePhoto::Opacite);
        if !arme && !(m.control_key() && m.alt_key() && m.shift_key()) {
            return false;
        }
        self.renderer.sync_spatial_index(&self.store);
        let Some(visee) = self
            .pick_candidates_at(wx, wy)
            .into_iter()
            // Armé par le menu, le geste ne vaut que sur les photos choisies : ailleurs, on clique.
            .find(|c| c.kind == PickKind::Image && (!arme || self.est_deja_selectionne(c)))
        else {
            return false;
        };
        let board = self.store.project.active_board_id.clone();
        let Some(largeur) = self.store.image(&board, &visee.id).map(|i| i.width) else {
            return false;
        };
        if !self.store.selected_image_ids.contains(&visee.id) {
            self.store.clear_selection();
            self.store.set_selected_image_ids(vec![visee.id.clone()]);
        }
        let departs = self
            .store
            .selected_image_ids
            .iter()
            .filter_map(|id| self.store.image(&board, id))
            .map(|i| (i.id.clone(), i.opacite))
            .collect();
        self.store.begin_live_edit();
        self.glisser.opacite = Some(SessionOpacite {
            x_depart: self.mouse_pos.0,
            largeur: (largeur * self.store.viewport().scale).max(f64::MIN_POSITIVE),
            departs,
            bougee: false,
        });
        true
    }

    /// La main bouge pendant le geste : chaque image prend son opacité de départ, poussée de la
    /// distance parcourue sur la largeur de l'image.
    pub(crate) fn glisser_l_opacite(&mut self, x: f64) {
        let Some(session) = self.glisser.opacite.as_mut() else {
            return;
        };
        session.bougee |= x != session.x_depart;
        let delta = (x - session.x_depart) / session.largeur;
        let board = self.store.project.active_board_id.clone();
        let departs = std::mem::take(&mut session.departs);
        self.store.pousser_l_opacite(&board, &departs, delta);
        if let Some(session) = self.glisser.opacite.as_mut() {
            session.departs = departs;
        }
        self.sonder();
    }

    /// Le lâcher : le geste se referme sur un seul `Ctrl+Z`, ou sur rien s'il n'a pas bougé.
    pub(crate) fn lacher_l_opacite(&mut self) {
        let Some(session) = self.glisser.opacite.take() else {
            return;
        };
        if session.bougee {
            self.store.end_live_edit();
        } else {
            self.store.cancel_live_edit();
        }
    }

    /// `Échap` pendant le geste : chaque image reprend son opacité, la pile d'undo n'en garde rien.
    pub(crate) fn annuler_l_opacite(&mut self) -> bool {
        if self.glisser.opacite.take().is_none() {
            return false;
        }
        self.store.cancel_live_edit();
        self.sonder();
        true
    }
}

#[cfg(test)]
mod tests;
