//! **Étirer, c'est pousser, sous la main** (fiche 278) : le bureau appelle la fonction du noyau
//! ([`glucose_core::store::Store::etirer_pour_contenir`]) à chaque changement d'étendue, dans le
//! geste ouvert, et fait glisser ce qu'elle a poussé (fiche 292). Un seul `Ctrl+Z` rend tout.

use super::resize::ResizeTarget;
use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::types::MembraneMode;

impl GlucoseApp {
    /// Les membranes où ces nœuds viennent d'arriver ou de grandir se mettent à la taille de leur
    /// contenu, avec la marge de leur mode (fiche 315) ; ce qu'elles rencontrent glisse. Rend vrai si une boîte a changé.
    pub(crate) fn etirer_autour_de(
        &mut self,
        board: &str,
        ids: &[String],
        origines: &mut Vec<(String, Rect)>,
    ) -> bool {
        self.en_glissant(board, |app| app.store.etirer_autour(board, ids, origines))
    }

    /// Cette membrane, si elle est étirée, grandit pour contenir son contenu et pousse.
    pub(crate) fn etirer_la_membrane(&mut self, board: &str, membrane: &str) -> bool {
        self.en_glissant(board, |app| {
            app.store
                .etirer_pour_contenir(board, membrane, &mut Vec::new())
        })
    }

    /// **Pendant qu'on tire une poignée** : une étirée dont on tire la boîte pousse ses voisins
    /// pas à pas (la loi de départ, sans dérive : la reculer les ramène) — **et tout nœud dont on tire la
    /// poignée en fait autant** (🐞 77) ; un nœud qu'on tire dans une étirée l'étire, et elle pousse à son tour.
    pub(crate) fn etirer_pendant_le_tirage(&mut self, cible: &ResizeTarget, depart: Rect) {
        let (board, id) = (self.store.project.active_board_id.clone(), cible.id());
        let mut origines = (self.resize_session.as_mut())
            .map(|s| std::mem::take(&mut s.pousses))
            .unwrap_or_default();
        // **Toute boîte qui grandit pousse** (🐞 77, le chef, 10/12 ; sa règle du 08/12 appliquée à tous) :
        // un texte, une note, une membrane — étirée ou non — dont on tire la poignée pousse ses voisins
        // par la même loi que l'écriture et que l'étirée, pas à pas, sans dérive (la reculer les ramène).
        if !origines.iter().any(|o| o.0 == id) {
            origines.push((id.to_string(), depart));
        }
        self.en_glissant(&board, |app| {
            app.store.pousser_en_ecrivant(&board, &mut origines, id);
        });
        // Un nœud qu'on tire dans une étirée l'étire, et elle pousse à son tour.
        if self.store.mode_de(id) != Some(MembraneMode::Stretched) {
            self.etirer_autour_de(&board, &[id.to_string()], &mut origines);
        }
        if let Some(session) = self.resize_session.as_mut() {
            session.pousses = origines;
        }
    }

    /// **La poignée bute sur un mur** (🐞 78, sa règle du 10/12) : la boîte que la main demande est
    /// ramenée à la plus grande qui ne met, sous une photo verrouillée, ni le nœud tiré ni ce qu'il
    /// pousse. Une photo tournée n'est pas bornée (sa boîte tournée n'est pas la tirée).
    pub(crate) fn borner_au_mur(&self, cible: &ResizeTarget, rect: Rect) -> Rect {
        if matches!(
            cible,
            ResizeTarget::Image { rotation, .. } if *rotation != 0.0
        ) || matches!(
            cible,
            ResizeTarget::Folder { .. } | ResizeTarget::Groupe { .. }
        ) {
            return rect;
        }
        let origines: &[(String, Rect)] = (self.resize_session.as_ref())
            .map(|s| s.pousses.as_slice())
            .unwrap_or_default();
        let board = &self.store.project.active_board_id;
        self.store.borner_au_mur(board, origines, cible.id(), rect)
    }

    /// **Au lâcher** : une étirée ne reste pas plus petite que son contenu — dans le même geste.
    pub(crate) fn etirer_au_relachement(&mut self, cible: &ResizeTarget) {
        let board = self.store.project.active_board_id.clone();
        self.etirer_la_membrane(&board, cible.id());
    }
}
