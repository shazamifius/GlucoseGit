//! **La carte d'accueil laisse la place** (🐞 606) : elle restait au milieu du travail, plus grosse que les idées.
//!
//! Elle s'en va avec la première idée écrite, dans le même geste : « Annuler » rend les deux. Déplacée, changée, reliée, colorée ou
//! rangée, elle est à l'utilisateur, et reste.

use super::{la_carte, rien_n_est_de_sa_main};
use crate::app::GlucoseApp;
use crate::interactions::tools::DE_NAISSANCE;
use crate::mots_d_accueil::{de_glucose, DANS_LA_NEUVE};
use crate::renderer::TextEditSession;
use glucose_core::store::BIENVENUE;
use glucose_core::types::{Annotation, Board};

/// La carte de ce tableau, telle que Glucose l'a posée.
fn intacte(tableau: &Board) -> Option<&Annotation> {
    let carte = tableau.annotation(BIENVENUE)?;
    let Annotation::Text {
        x,
        y,
        text,
        color: None,
        membrane_id: None,
        temporal_anchor: None,
        domains,
        ..
    } = carte
    else {
        return None;
    };
    let reliee = tableau.fleches().any(|a| {
        let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = a
        else {
            return false;
        };
        [source_id, target_id]
            .iter()
            .any(|b| b.as_deref() == Some(BIENVENUE))
    });
    ((*x, *y) == (0.0, 0.0) && de_glucose(text) && domains.is_empty() && !reliee).then_some(carte)
}

impl GlucoseApp {
    /// **Une idée vient de s'écrire** : la carte s'en va, dans le geste ouvert.
    pub(crate) fn laisser_la_place(&mut self, tableau: &str, ecrite: &TextEditSession) {
        // Lu et refermé, rien n'est écrit : elle n'a pas à partir, ni chez les autres (🐞 674).
        if !self.la_saisie_a_ecrit() {
            return;
        }
        let dit = ecrite.buffer.trim();
        if ecrite.ann_id == BIENVENUE || dit.is_empty() || DE_NAISSANCE.contains(&dit) {
            return;
        }
        let la = self.store.board(tableau);
        if la.and_then(intacte).is_some() {
            // Retirer vide le choix ; celui de l'utilisateur n'a rien à voir avec elle : `Suppr` après avoir écrit vise encore son texte.
            let mut choisis = self.store.selected_annotation_ids.to_vec();
            choisis.retain(|id| id != BIENVENUE);
            self.store.remove_annotations(tableau, &[BIENVENUE]);
            self.store.set_selected_annotation_ids(choisis);
        }
    }

    /// **La carte parle de l'interface qu'on a sous les yeux**, connue seulement une fois la fenêtre ouverte. Avant tout geste : elle
    /// est l'état de départ du document, pas un changement.
    pub(super) fn dire_l_accueil_de_cette_interface(&mut self) {
        if self.ui.neuve.is_none() || self.disque.ecriture.is_some() || self.store.undo_depth() > 0
        {
            return;
        }
        let autre =
            |c: &Annotation| matches!(c, Annotation::Text { text, .. } if text != DANS_LA_NEUVE);
        let Some(tableau) = self.store.active_board() else {
            return;
        };
        if !intacte(tableau).is_some_and(autre) {
            return;
        }
        let tableau = tableau.id.clone();
        let carte = la_carte(&self.renderer, DANS_LA_NEUVE);
        self.store.remove_annotations(&tableau, &[BIENVENUE]);
        self.store.add_annotation(&tableau, carte);
        rien_n_est_de_sa_main(&mut self.store);
        self.disque.depart = Some(self.store.project.clone());
        self.saved_version = self.store.version;
    }
}

#[cfg(test)]
mod tests;
