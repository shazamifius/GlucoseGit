//! **Un geste que le système annule ne fait rien** (🐞 518). Un appel, l'écran qui se verrouille, le geste qui ramène à l'accueil : le
//! doigt n'est plus à Glucose, et personne n'a choisi de lâcher là. Ce qu'il tenait revient à sa place, sans pas d'annulation ;
//! ni menu, ni bouton, ni glisser qui continue.

use crate::app::GlucoseApp;
use crate::dock::champ::Saisie;

impl GlucoseApp {
    /// Le système reprend ce doigt. Les autres, s'il en reste, continuent comme après un geste fini.
    pub(super) fn annuler_un_doigt(&mut self, id: u64) {
        let menait = std::mem::take(&mut self.toucher.doigts.seul);
        // Le rectangle d'un appui long est à lui, le premier doigt levé ou non.
        let pris = self.toucher.pris.take().is_some();
        self.toucher.appui = None;
        self.toucher.bref = None;
        self.toucher.doigts.poses.retain(|(i, _)| *i != id);
        if menait || pris {
            self.renoncer_au_geste();
        }
    }

    /// **Glucose passe derrière** : les doigts encore posés ne reviendront pas, qu'Android les ait annulés ou non.
    pub(crate) fn oublier_les_doigts(&mut self) {
        self.oublier_l_attente();
        while let Some((id, _)) = self.toucher.doigts.poses.first().copied() {
            self.annuler_un_doigt(id);
        }
        self.toucher.attente = None;
    }

    /// Ce que le doigt tenait, rendu tel qu'il l'avait pris : le pendant, sans rien faire, de [`GlucoseApp::handle_mouse_up`].
    fn renoncer_au_geste(&mut self) {
        // Le dernier mouvement n'est pas à lire : on n'ira pas plus loin.
        self.boutons.mouvement_en_attente = None;
        self.boutons.gauche = false;
        // Le document : ce qu'un geste ouvert y a écrit s'en va.
        self.abandonner_le_glisser();
        self.cancel_resize();
        self.annuler_l_opacite();
        let tenait = [
            self.bend_session.take().is_some(),
            self.ui.zones.tenue.take().is_some(),
            self.ui.storyboard.tenue.take().is_some(),
        ];
        let tracait = self.draw_session.take().is_some();
        if tracait || tenait.contains(&true) {
            self.store.cancel_live_edit();
        }
        if tracait {
            // L'outil reste en main, comme pour un trait trop court ; « Flèche ajoutée » mentirait.
            self.store.clear_selection();
            self.ui.active_tool = crate::ui::ActiveTool::Arrow;
            self.ui.current_toast = None;
        }
        // Ce qui n'attendait que le lever.
        self.ui.placement.trace = None;
        self.selection_box = None;
        self.cadre = Default::default();
        self.au_relache = None;
        self.text_drag = None;
        self.ui.appui_dans_la_fenetre = None;
        if let Some((question, _)) = &mut self.ui.question {
            question.sous_le_doigt = None;
        }
        // Ce qu'on tirait dans l'interface.
        self.ui.onglets.tenu = None;
        self.ui.bande_tenue = false;
        self.minimap_tenue = false;
        self.dock_manager.drag = None;
        self.dock_manager.temps.glisse = false;
        if let Some(ancrage) = &mut self.ui.ancrage {
            ancrage.glisse = None;
        }
        self.relacher_la_roue();
        self.relacher_la_frise();
        self.rendre_le_champ();
        // La vue reste où le doigt l'a menée : elle n'est pas du travail, et la ramener ferait un saut de plus.
        self.is_panning = false;
        self.elan = Default::default();
        self.update_cursor();
        self.sonder();
    }

    /// Un nombre réglé en glissant reprend sa valeur d'avant ; il ne s'ouvre pas à la frappe.
    fn rendre_le_champ(&mut self) {
        let Some(Saisie::Tenu { champ, depart, .. }) = self.dock_manager.champ else {
            return;
        };
        self.dock_manager.champ = None;
        champ.ecrire(&mut self.dock_manager, depart.1);
    }
}

#[cfg(test)]
mod tests;
