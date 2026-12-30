//! **Quelles listes défilent sous le doigt** (🐞 422) : la palette, un tiroir qui cache une part de son contenu, les domaines, la
//! Time Machine — celles que la molette fait défiler. Une liste montrée entière n'attend pas : ses boutons répondent dès l'appui.

use crate::app::GlucoseApp;
use crate::dock::TabId;
use crate::params::Pointer;

impl GlucoseApp {
    /// **Une liste qui ne montre pas tout est-elle sous ce point ?** Un réglage qui se tire (la réglette de la Time Machine), la
    /// poignée d'un tiroir, non : ils répondent tout de suite.
    pub(super) fn une_liste_defile_sous(&self, (x, y): (f64, f64)) -> bool {
        if self.ui.question.is_some() {
            return self.la_palette_cache_des_rangees();
        }
        let devant = self.ui.ancrage.is_some() || self.ui.context_menu_at.is_some();
        if devant || self.ui.sans_interface() {
            return false;
        }
        let p = Pointer {
            x: x as f32,
            y: y as f32,
        };
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let ecran = self.screen_frame(largeur, hauteur);
        let places = crate::dock::places(&self.dock_manager, &self.store, ecran);
        let sous = places.iter().rev().find(|b| b.contains_point(p.x, p.y));
        let Some(tiroir) = sous.filter(|b| !b.grip_contains_point(p.x, p.y)) else {
            return false;
        };
        let contenu = crate::dock::panneau_sous(&self.dock_manager, &self.store, ecran, p);
        let cache_des_rangees = match contenu {
            Some((TabId::Temps, cadre)) => {
                let l = crate::dock::temps::layout_temps_panel(cadre, &self.dock_manager.temps);
                if l.reglette.contains(p.x, p.y) {
                    return false;
                }
                l.cachees > 0 && p.y >= l.liste_y
            }
            Some((TabId::Domains, cadre)) => {
                let ui = &self.dock_manager.domains;
                crate::dock::domains::layout_domains_panel(cadre, &self.store, ui).hidden > 0
            }
            _ => false,
        };
        cache_des_rangees || tiroir.naturelle > tiroir.height
    }

    /// La liste sous ce point suit le doigt de `dy` pixels — par la loi du pavé, et celle où il s'est posé, même s'il en sort.
    pub(super) fn defiler_sous(&mut self, depart: (f64, f64), dy: f64) {
        self.mouse_pos = depart;
        let pas = winit::dpi::PhysicalPosition::new(0.0, dy);
        let pave = winit::event::MouseScrollDelta::PixelDelta(pas);
        self.molette_prise_avant_le_canevas(pave);
    }

    /// **L'interface est sous ce doigt** : l'appui long n'y est pas le clic droit du canevas. Il l'ouvrait, et lâchait ce que le
    /// doigt tirait ; sur le vide de la bande du haut, le menu du canevas venait aussi (🐞 518).
    pub(in crate::interactions::toucher) fn l_interface_tient_le_doigt(
        &self,
        ici: (f64, f64),
    ) -> bool {
        let devant = self.ui.question.is_some() || self.toucher.attente_du_doigt.is_some();
        !devant && self.un_morceau_sous(ici)
    }
}
