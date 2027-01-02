//! **Quels boutons attendent que le doigt se lève** (🐞 625) : ceux où un geste ordinaire peut commencer sans les viser, au bas de l'écran,
//! dans une feuille ou un menu. Ce qui se tire (un curseur, une poignée, la minicarte) répond tout de suite.

use crate::app::GlucoseApp;

impl GlucoseApp {
    pub(super) fn un_bouton_attend_sous(&self, ici: (f64, f64)) -> bool {
        // Une question répond déjà au lever, et garde ses propres gestes.
        if self.ui.question.is_some() || self.ui.roue.is_some() || self.ui.ancrage.is_some() {
            return false;
        }
        let (x, y) = (ici.0 as f32, ici.1 as f32);
        let taille = self.taille_de_la_fenetre();
        let typo = &self.renderer.typography;
        let barre = || {
            let ecran = (self.ui.ecran_visible(taille), self.ui.scale_factor);
            let origine = self.ui.origine_du_groupe;
            let store = self.ui.sous_les_barres(&self.store)?;
            crate::ui::action_bar::layout_action_bar(store, typo, ecran, origine)
        };
        let message = || {
            let la = (self.ui.current_toast.as_ref()).is_some_and(crate::ui::Toast::se_voit);
            self.ui
                .pose_du_message(taille, &self.store, typo)
                .filter(|_| la)
        };
        let dans = |p: crate::ui::toast::Pose| {
            let dans = |(g, h, l, b): (f32, f32, f32, f32)| {
                (g..=g + l).contains(&x) && (h..=h + b).contains(&y)
            };
            dans(p.pilule) || p.bouton.is_some_and(dans)
        };
        self.ui.context_menu_at.is_some()
            || self.la_neuve_est_sous(ici)
            || message().is_some_and(dans)
            || barre().is_some_and(|b| crate::ui::action_bar::covers(&b, x, y))
    }
}
