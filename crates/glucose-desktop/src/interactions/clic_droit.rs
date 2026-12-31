//! **Le clic droit choisit ce qu'il vise** (🐞 37) : sur un nœud que la sélection ne porte pas,
//! le menu proposait ceux du vide. Un membre de la sélection la garde entière ; l'intérieur d'une
//! membrane reste du vide — c'est là qu'on colle ; sous l'interface, rien ne se choisit.

use crate::app::GlucoseApp;
use glucose_core::hit_priority::{PickKind, PickOwner};

impl GlucoseApp {
    pub(crate) fn choisir_sous_le_clic_droit(&mut self) {
        // La fenêtre des liens a sa propre visée ; une saisie en cours garde sa carte.
        if self.store.fenetre_des_liens().is_some()
            || self.editing_session.is_some()
            || self.la_souris_est_sur_l_interface()
        {
            return;
        }
        let vp = self.store.viewport();
        let (wx, wy) = vp.vers_le_monde((self.mouse_pos.0, self.mouse_pos.1));
        self.renderer.sync_spatial_index(&self.store);
        let Some(vise) = self.pick_candidate_at(wx, wy) else {
            return;
        };
        if vise.kind == PickKind::MembraneBody
            || vise.owner == PickOwner::Groupe
            || self.est_deja_selectionne(&vise)
        {
            return;
        }
        self.store.clear_selection();
        self.select_node(&vise);
    }

    /// La bande du haut, un tiroir, les barres du bas ou la carte réduite sont-ils sous la souris ?
    fn la_souris_est_sur_l_interface(&self) -> bool {
        if self.ui.sans_interface() {
            return false;
        }
        let (w, h) = self.taille_de_la_fenetre();
        let ecran = self.screen_frame(w, h);
        let y = self.mouse_pos.1 as f32;
        let visible = self.ui.ecran_visible((w, h));
        let typo = &self.renderer.typography;
        let barres = (self.ui.sous_les_barres(&self.store)).and_then(|store| {
            crate::ui::couleurs::sommet_des_barres(store, typo, (visible, ecran.scale))
        });
        barres.is_some_and(|sommet| y >= sommet) || self.un_morceau_sous(self.mouse_pos)
    }

    /// **La bande du haut, sa languette et sa barre dépliée, un tiroir ou la carte réduite sont-ils là ?** Les barres du bas, qui
    /// suivent la sélection, n'y sont pas : on n'en connaît que la hauteur, et un texte se lit à côté d'elles.
    pub(crate) fn un_morceau_sous(&self, (x, y): (f64, f64)) -> bool {
        if self.ui.sans_interface() {
            return false;
        }
        let (x, y) = (x as f32, y as f32);
        let (w, h) = self.taille_de_la_fenetre();
        let ecran = self.screen_frame(w, h);
        let dans = |(bx, by, bw, bh): (f32, f32, f32, f32)| {
            x >= bx && x <= bx + bw && y >= by && y <= by + bh
        };
        let s = crate::theme::clamp_ui_scale(ecran.scale);
        let carte = crate::ui::minimap::place(self.ui.ecran_visible((w, h)), s);
        let rail = self
            .ui
            .rail
            .actif
            .then(|| crate::ui::rail::layout_rail(&self.ui, &self.renderer.typography, (w, h)));
        y < ecran.header_h
            || carte.is_some_and(dans)
            || rail.is_some_and(|r| dans(r.languette) || r.panneau.is_some_and(dans))
            || self.un_tiroir_sous((x, y))
            || self.la_neuve_est_sous(self.mouse_pos)
    }
}

#[cfg(test)]
#[path = "clic_droit/tests.rs"]
mod tests;
