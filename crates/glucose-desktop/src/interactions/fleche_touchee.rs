//! **Flèche en main, toucher un texte puis un autre les relie** (fiche 725). C'est ce qu'un doigt essaie d'abord, et rien ne
//! se passait. Le premier touché brille, la phrase devient « Touche l'autre texte », et toucher le vide renonce ; glisser de
//! l'un à l'autre marche comme avant.
//!
//! La flèche née de deux touchers finit par le chemin de toutes les autres ([`GlucoseApp::finish_draw`]) : la même question si
//! elle en double une, le même pas d'annulation.

use super::tools::DrawSession;
use crate::app::GlucoseApp;
use crate::ui::ActiveTool;
use glucose_core::types::Annotation;

/// Le premier des deux : son tableau, son nœud, et le point du monde touché.
#[derive(Debug, Clone, PartialEq)]
pub struct Depart {
    pub tableau: String,
    pub noeud: String,
    pub point: (f64, f64),
}

impl GlucoseApp {
    /// **Le second touché** : la flèche du geste part du premier. Rend `false` si ce toucher n'est pas celui-là.
    pub(super) fn relier_au_premier_touche(
        &mut self,
        board: &str,
        session: &mut DrawSession,
    ) -> bool {
        // Un second doigt, ou l'appui long, finit le geste du premier : relier n'était pas demandé.
        if self.un_doigt_est_pose() {
            return false;
        }
        let (Some(depart), Some(cible)) = (&session.depart, &session.source) else {
            return false;
        };
        if depart.noeud == *cible || !self.il_tient(depart) {
            return false;
        }
        self.store.update_annotation(board, &session.id, |fleche| {
            if let Annotation::Arrow {
                x,
                y,
                source_id,
                target_id,
                ..
            } = fleche
            {
                (*x, *y) = depart.point;
                *source_id = Some(depart.noeud.clone());
                *target_id = Some(cible.clone());
            }
        });
        session.source = Some(depart.noeud.clone());
        true
    }

    /// **Un toucher qui n'a rien tracé** : l'outil reste en main, et le texte touché attend l'autre.
    pub(super) fn retenir_le_toucher(&mut self, session: DrawSession) {
        self.store.cancel_live_edit();
        self.store.clear_selection();
        self.ui.active_tool = ActiveTool::Arrow;
        self.ui.depart = match (session.source, session.depart) {
            (_, avant) if self.un_doigt_est_pose() => avant,
            (Some(noeud), _) => Some(Depart {
                tableau: self.store.project.active_board_id.clone(),
                noeud,
                point: session.start,
            }),
            (None, avant) => {
                if avant.is_none() {
                    self.annoncer("Rien de relié : glisse d'un texte à l'autre");
                }
                None
            }
        };
        self.sonder();
    }

    /// **Avant chaque image** : l'outil rendu, un autre tableau, le texte parti, et il n'y a plus de premier.
    pub(crate) fn tenir_le_depart(&mut self) {
        let garde = |d: &_| self.ui.active_tool == ActiveTool::Arrow && self.il_tient(d);
        if !self.ui.depart.as_ref().is_some_and(garde) {
            self.ui.depart = None;
        }
    }

    fn il_tient(&self, depart: &Depart) -> bool {
        let ici = &self.store.project.active_board_id;
        depart.tableau == *ici && self.store.boite_d_un_noeud(ici, &depart.noeud).is_ok()
    }
}

#[cfg(test)]
#[path = "fleche_touchee/tests.rs"]
mod tests;
