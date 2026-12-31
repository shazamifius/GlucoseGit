//! **La main sur l'interface neuve** (fiche 708) : la rangée du bas et les deux coins du haut. Une case fait ce que faisait son
//! bouton dans la barre, par le même chemin ; sa place vient du dessin ([`crate::ui::neuve`]).

use crate::app::GlucoseApp;
use crate::params::{Pointer, ScreenFrame};
use crate::ui::neuve::coins::{self, Coin};
use crate::ui::neuve::rangee::{self, Geste};
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::{boutons, ActiveTool, UiAction};

impl GlucoseApp {
    /// **Un clic sur elle** : pris, il ne descend pas plus loin, même entre deux cases.
    pub(super) fn click_la_neuve(&mut self, pointer: Pointer, screen: ScreenFrame) -> bool {
        let ici = (pointer.x, pointer.y);
        let typo = &self.renderer.typography;
        if let Some(coin) =
            coins::placer(&self.ui, typo, screen.width).and_then(|c| coins::sous(&c, ici))
        {
            match coin {
                Coin::Nom => self.ouvrir_le_menu_du_nom(),
                Coin::Partager => self.apply_ui_action(UiAction::ToggleCollab, screen),
            }
            return true;
        }
        let Some(sous) = self.sous_la_rangee(ici, (screen.width, screen.height)) else {
            return false;
        };
        let Some(case) = sous else {
            return true;
        };
        match case.geste {
            // L'outil déjà en main se repose : ici, aucun bouton « Sélection » ne le ferait.
            Geste::Barre(UiAction::SelectTool(_)) if case.active => {
                self.ui.active_tool = ActiveTool::Select;
            }
            Geste::Barre(action) => {
                if super::chrome::se_fait_dans_le_passe(&action) || !self.refuser_dans_le_passe() {
                    if let Some(a) = boutons::effet_du_bouton(&mut self.ui, action) {
                        self.apply_ui_action(a, screen);
                    }
                }
            }
            Geste::Commande(commande) => _ = self.executer(commande),
        }
        true
    }

    /// La case sous ce point ; `Some(None)` : la plaque, entre deux. Un tiroir ouvert passe par-dessus elle, et garde son clic.
    fn sous_la_rangee(&self, ici: (f32, f32), ecran: (f32, f32)) -> Option<Option<rangee::Case>> {
        let mut rangee = rangee::placer(self.vu(), &self.ui, ecran)?;
        let sous = rangee::sous(&rangee, ici)?;
        (!self.un_tiroir_sous(ici)).then(|| sous.map(|i| rangee.cases.swap_remove(i)))
    }

    /// L'interface neuve est-elle sous ce point : sa rangée, ou sa bande ?
    pub(super) fn la_neuve_est_sous(&self, (x, y): (f64, f64)) -> bool {
        let ici = (x as f32, y as f32);
        self.ui.neuve.is_some()
            && (ici.1 < self.ui.header_height()
                || (self.sous_la_rangee(ici, self.taille_de_la_fenetre())).is_some())
    }

    /// **La case survolée s'éclaire** : l'image ne se refait que si elle change. Un doigt ne survole rien.
    pub(super) fn suivre_la_rangee(&mut self) {
        if self.ui.neuve.is_none() {
            return;
        }
        let (ici, ecran) = (self.pointer(), self.taille_de_la_fenetre());
        let rangee = rangee::placer(self.vu(), &self.ui, ecran);
        let survol = rangee
            .and_then(|r| rangee::sous(&r, (ici.x, ici.y)))
            .flatten()
            .filter(|_| !self.un_doigt_est_pose() && !self.un_tiroir_sous((ici.x, ici.y)));
        if let Some(n) = self.ui.neuve.as_mut().filter(|n| n.survol != survol) {
            n.survol = survol;
            self.sonder();
        }
    }

    /// **Le menu du nom** : le document, ses tableaux, et tout ce que la barre portait. Au doigt, à la taille d'un doigt.
    fn ouvrir_le_menu_du_nom(&mut self) {
        let ouvert = self.vu().onglets().find(|o| o.2);
        let Some(id) = ouvert.map(|(id, ..)| id.to_string()) else {
            return;
        };
        self.ui.onglets.menu = Some(MenuDesOnglets::Document(id));
        self.ui.context_menu_at = Some((self.ui.marges.gauche, self.ui.header_height()));
        self.ui.menu_au_doigt = self.au_doigt();
        self.sonder();
    }

    /// **« Tous les outils »** : ce que portait la barre, dans son ordre, au même endroit.
    pub(super) fn ouvrir_tous_les_outils(&mut self) {
        self.ui.onglets.menu = Some(MenuDesOnglets::Outils);
        self.ui.context_menu_at = Some((self.ui.marges.gauche, self.ui.header_height()));
        self.sonder();
    }

    /// **Un bouton de l'ancienne barre, choisi dans leur liste** : ce qu'il faisait, comme il le faisait.
    pub(super) fn faire_le_bouton(&mut self, rang: usize) {
        let boutons = boutons::les_boutons(&self.ui, &self.renderer.typography);
        let Some(action) = boutons.into_iter().nth(rang).map(|b| b.action) else {
            return;
        };
        if super::chrome::se_fait_dans_le_passe(&action) || !self.refuser_dans_le_passe() {
            let (l, h) = self.taille_de_la_fenetre();
            let ecran = self.screen_frame(l, h);
            if let Some(a) = boutons::effet_du_bouton(&mut self.ui, action) {
                self.apply_ui_action(a, ecran);
            }
        }
    }
}

#[cfg(test)]
mod tests;
