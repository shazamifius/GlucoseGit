//! **Quel tableau du passé on regarde, et par quelle caméra** (🐞 404). Un tableau que le présent a toujours se regarde par lui,
//! comme avant ; un tableau supprimé se prête au présent le temps du regard, sans rien écrire dans le document.

use crate::app::GlucoseApp;
use glucose_core::persist::histoire::Vue;

impl GlucoseApp {
    /// **Va à ce tableau**, là où l'on est : au présent, il devient l'actif ; dans le passé, il se montre tel qu'il était. Faux s'il
    /// n'y est pas.
    pub(crate) fn regarder_le_tableau(&mut self, id: &str) -> bool {
        let Some(v) = self.disque.voyage.as_mut() else {
            return self.store.try_set_active_board_id(id).is_ok();
        };
        if v.passe.board(id).is_none() {
            return false;
        }
        v.voulu = Some(id.to_string());
        self.poser_le_regard();
        true
    }

    /// Celui qu'on a choisi dans le passé, sinon celui du présent, sinon celui que le passé regardait : le premier qui y soit.
    /// Seul un choix de la main change d'onglet au présent.
    pub(super) fn poser_le_regard(&mut self) {
        let Some(v) = self.disque.voyage.as_mut() else {
            return;
        };
        let present = self.store.active_board_id().to_string();
        let y_est = |id: &String| v.passe.board(id).is_some();
        let choisi = (v.voulu.clone().filter(y_est))
            .or(Some(present).filter(y_est))
            .unwrap_or_else(|| v.passe.active_board_id().to_string());
        let de_la_main = v.voulu.as_ref() == Some(&choisi) && self.store.board(&choisi).is_some();
        let au_present = self.store.active_board_id() == choisi;
        if de_la_main || au_present {
            self.store.preter_un_tableau(None);
            if !au_present {
                self.store.set_active_board_id(choisi.clone());
            }
        } else {
            self.store
                .preter_un_tableau(v.passe.board(&choisi).cloned());
        }
        v.passe.set_active_board_id(choisi);
    }

    /// **La caméra du passé suit celle du présent**, à chaque image : la main se déplace au
    /// présent comme d'habitude, et l'on regarde le passé d'où l'on est.
    pub(crate) fn suivre_la_camera_du_passe(&mut self) {
        let Some(v) = self.disque.voyage.as_mut() else {
            return;
        };
        let montre = v.passe.active_board_id().to_string();
        Vue::de(&self.store.project).poser(&mut v.passe.project);
        v.passe.project.active_board_id.clone_from(&montre);
        v.passe.focus.clone_from(&self.store.focus);
        (v.passe.largeurs_des_rideaux).clone_from(&self.store.largeurs_des_rideaux);
        // Au présent, quelqu'un a pu changer de tableau, ou retirer celui-ci.
        if self.store.active_board().is_none_or(|b| b.id != montre) {
            self.poser_le_regard();
        }
        if let (Some(b), Some(v)) = (self.store.active_board(), self.disque.voyage.as_mut()) {
            v.passe.set_viewport(&b.id, b.viewport);
        }
    }
}

#[cfg(test)]
#[path = "regard_tests.rs"]
mod tests;
