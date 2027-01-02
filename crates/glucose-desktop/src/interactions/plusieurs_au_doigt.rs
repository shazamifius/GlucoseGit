//! **« Plusieurs »** (🐞 594) : choisir plusieurs nœuds l'un après l'autre, sans touche ni appui long.
//!
//! Le geste existait — tenir le doigt, puis glisser —, et rien à l'écran ne l'annonçait. C'est un outil comme les autres :
//! un bouton l'allume, le même le repose. En main, chaque nœud touché s'ajoute, ou se retire s'il y était ; un toucher dans le vide
//! le repose et garde le choix. Le reste ne change pas de sens : glisser un nœud choisi les déplace tous, glisser dans le vide
//! déplace la vue, l'appui long ouvre son menu ou trace son rectangle, qui ajoute.

use super::selection::{Cadre, Sens};
use crate::app::GlucoseApp;
use crate::ui::ActiveTool;
use glucose_core::hit_priority::{PickCandidate, PickKind, PickOwner};

impl GlucoseApp {
    /// **L'appui sur le canevas, l'outil en main.** À la souris, un nœud neuf s'ajoute tout de suite, pour se voir et se déplacer avec
    /// les autres ; le reste se décide au lever ([`Self::basculer_ce_qui_est_touche`]). `Maj` et `Ctrl` gardent leur sens. Faux sous un
    /// autre outil.
    pub(super) fn toucher_pour_choisir(&mut self, (x, y): (f64, f64)) -> bool {
        let m = self.modifiers;
        if self.ui.active_tool != ActiveTool::Plusieurs || m.shift_key() || m.control_key() {
            return false;
        }
        self.commit_editing();
        self.renderer.sync_spatial_index(&self.store);
        (self.pick_cycle, self.au_relache) = (None, None);
        let sous = self.pick_candidates_at(x, y);
        let vise = sous.iter().find(|c| c.owner != PickOwner::Groupe).cloned();
        let touche = Cadre {
            vise: vise.clone(),
            sens: Sens::Basculer,
            depart: self.mouse_pos,
        };
        // Une poignée qui se voit se tire ; touchée, elle est son nœud. Celle du groupe n'est à aucun.
        let prise = sous.first().is_some_and(|c| c.kind.est_une_prise());
        if prise && (self.begin_arrow_bend(x, y) || self.begin_resize_at(x, y)) {
            if vise.is_some() {
                self.cadre = touche;
            }
            return true;
        }
        match vise {
            Some(noeud) if !self.est_du_vide(&noeud) => {
                let choisi = self.est_deja_selectionne(&noeud);
                // Au doigt, ce qui n'est pas choisi ne part pas avec lui : il glisse la vue (🐞 611).
                if choisi || self.au_doigt() {
                    self.cadre = touche;
                } else {
                    self.choisir_le_noeud(&noeud, true);
                }
                if self.au_doigt() && !choisi {
                    self.is_panning = true;
                } else {
                    self.init_item_drag(x, y);
                }
            }
            _ if self.au_doigt() => {
                self.cadre = touche;
                self.is_panning = true;
            }
            _ => {
                self.start_selection_box(self.mouse_pos.0, self.mouse_pos.1);
                self.cadre = touche;
            }
        }
        true
    }

    /// Le dedans d'une membrane, où la main tire la vue ou un rectangle au lieu de l'emporter : la même règle que sans l'outil
    /// ([`Self::appuyer_dans_une_membrane`]).
    fn est_du_vide(&self, noeud: &PickCandidate) -> bool {
        noeud.kind == PickKind::MembraneBody
            && match self.au_doigt() {
                true => self.est_son_vide(noeud),
                false => !self.est_deja_selectionne(noeud),
            }
    }

    /// **Le lever sur place** : le nœud touché entre dans le choix ou en sort ; le vide repose l'outil.
    pub(super) fn basculer_ce_qui_est_touche(&mut self, cadre: &Cadre) {
        let (x, y) = self.mouse_pos;
        if (x - cadre.depart.0).hypot(y - cadre.depart.1) > self.tremblement() {
            return;
        }
        match &cadre.vise {
            Some(noeud) => self.choisir_au_clic(noeud, Sens::Basculer),
            None => self.finir_de_choisir(),
        }
    }

    /// Le rectangle de l'appui long ajoute, l'outil en main, au lieu de remplacer.
    pub(super) fn ajouter_si_plusieurs(&mut self) {
        if self.ui.active_tool == ActiveTool::Plusieurs {
            self.cadre.sens = Sens::Ajouter;
        }
    }

    /// **Repose l'outil**, et garde le choix : touché dans le vide, ou devant ce qui emporte tout le choix — supprimer, entourer,
    /// écrire.
    pub(crate) fn finir_de_choisir(&mut self) {
        if self.ui.active_tool == ActiveTool::Plusieurs {
            self.lacher_l_outil();
        }
    }
}

#[cfg(test)]
mod tests;
