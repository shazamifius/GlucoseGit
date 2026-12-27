//! **Choisir et copier dans le passé** : la Time Machine montre un autre instant du document, où rien ne se change — mais
//! choisir et copier ne changent rien. Un texte effacé il y a trois jours se reprend d'un `Ctrl+C`, sans restaurer tout le
//! reste avec lui.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use glucose_core::hit_priority::PickOwner;

impl GlucoseApp {
    /// Fait ceci sur le passé qu'on regarde, comme on le ferait au présent. `None` si l'on est au présent.
    ///
    /// Le passé prend la place du document le temps de l'appel : seulement pour ce qui lit, ou choisit.
    fn dans_le_passe<R>(&mut self, faire: impl FnOnce(&mut Self) -> R) -> Option<R> {
        // La main a pu bouger la vue depuis la dernière image : on vise ce qu'elle a sous elle.
        self.suivre_la_camera_du_passe();
        let mut voyage = self.disque.voyage.take()?;
        std::mem::swap(&mut self.store, &mut voyage.passe);
        let fait = faire(self);
        std::mem::swap(&mut self.store, &mut voyage.passe);
        self.disque.voyage = Some(voyage);
        Some(fait)
    }

    /// **Un clic sur le canevas du passé** choisit ce qu'il touche, et dit ce qu'on peut en faire. Faux au présent.
    /// Le second clic sur un dossier y entre : regarder n'y change rien.
    pub(crate) fn choisir_dans_le_passe(&mut self) -> bool {
        if self.entrer_dans_un_dossier_du_passe() {
            return true;
        }
        self.dans_le_passe(|app| {
            let vue = app.store.viewport();
            let (x, y) = vue.vers_le_monde((app.mouse_pos.0, app.mouse_pos.1));
            app.renderer.sync_spatial_index(&app.store);
            let mut sous_la_main = app.pick_candidates_at(x, y).into_iter();
            let touche = sous_la_main.find(|c| c.owner != PickOwner::Groupe);
            if !app.modifiers.shift_key() {
                app.store.clear_selection();
            }
            if let Some(noeud) = touche {
                app.select_node(&noeud);
            }
            app.au_relache = None;
        });
        self.refuser_dans_le_passe()
    }

    fn entrer_dans_un_dossier_du_passe(&mut self) -> bool {
        let sous_la_main = self.dans_le_passe(|app| {
            let vue = app.store.viewport();
            let (x, y) = vue.vers_le_monde((app.mouse_pos.0, app.mouse_pos.1));
            app.renderer.sync_spatial_index(&app.store);
            let mut sous_la_main = app.pick_candidates_at(x, y).into_iter();
            let touche = sous_la_main.find(|c| c.owner != PickOwner::Groupe)?;
            let dossier = app.store.active_board()?.dossier(&touche.id)?;
            Some(dossier.child_board_id.clone())
        });
        let Some(dedans) = sous_la_main.flatten() else {
            return false;
        };
        let cle = format!("dossier du passé:{dedans}");
        let rang = self.click_count_at(&cle);
        self.remember_click(cle, rang);
        if rang < 2 || !self.regarder_le_tableau(&dedans) {
            return false;
        }
        self.sonder();
        true
    }

    /// `Ctrl+C`, `Ctrl+A` : ce que la commande a fait dans le passé ; `None` au présent, ou si elle y changerait le document.
    pub(crate) fn executer_dans_le_passe(&mut self, commande: Commande) -> Option<bool> {
        if !commande.choisit_ou_copie() {
            return None;
        }
        self.dans_le_passe(|app| app.executer(commande))
    }

    /// **Le menu du passé** : ce qui choisit, copie ou regarde. Faux au présent.
    pub(crate) fn ouvrir_le_menu_du_passe(&mut self) -> bool {
        if (self.dans_le_passe(Self::choisir_sous_le_clic_droit)).is_none() {
            return false;
        }
        self.ui.coude_vise = None;
        self.ui.onglets.menu = None;
        self.ui.context_menu_at = Some((self.mouse_pos.0 as f32, self.mouse_pos.1 as f32));
        self.ui.menu_au_doigt = false;
        self.sonder();
        true
    }
}
