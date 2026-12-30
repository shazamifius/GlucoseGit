//! **Coller dans un champ, au doigt** (🐞 445, fiche 635) : tenir le champ propose « Coller ».
//!
//! Au clavier, `Ctrl+V` suffisait ; un doigt n'avait que le clavier du téléphone. Une seule loi pour tous les champs — une
//! question, un panneau, un onglet, la roue — : le geste, puis le chemin du clavier, qui sait déjà ce que chacun admet.

use super::super::question::frappe::OuEcrire;
use crate::app::GlucoseApp;
use crate::interactions::presse_papiers;
use crate::interactions::text_edit::miroir::champs::Frappe;
use crate::params::Pointer;
use crate::ui::context_menu::{hit_context_menu, layout_context_menu};
use crate::ui::onglets::MenuDesOnglets;
use crate::ui::question::{champ_sous, placer, Suite};
use crate::ui::roue::Endroit;
use winit::event::MouseButton;

/// Ce que le système en dit sans le lire ; `None` s'il ne le dit pas.
fn un_texte_est_copie() -> Option<bool> {
    presse_papiers::ouvrir().map_or(Some(false), |a| a.porte_un_texte())
}

impl GlucoseApp {
    /// **Un texte est-il copié ?** Les champs vides le montrent par un bouton « Coller ». Demandé quand la réponse a pu changer :
    /// une question se pose, la fenêtre revient, Glucose vient de copier. La palette cherche : elle n'en porte pas.
    pub(crate) fn voir_si_un_texte_se_colle(&mut self) {
        let copie = un_texte_est_copie() == Some(true);
        self.dock_manager.discussion.collable = copie;
        if let Some((question, suite)) = &mut self.ui.question {
            question.collable = copie && !matches!(suite, Suite::Palette(_));
        }
    }

    /// Un champ où l'on écrit, ou qu'un toucher ouvrirait, est-il sous ce point ?
    pub(crate) fn un_champ_sous(&self, (x, y): (f64, f64)) -> bool {
        let p = Pointer {
            x: x as f32,
            y: y as f32,
        };
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let screen = self.screen_frame(largeur, hauteur);
        let typo = &self.renderer.typography;
        if let Some((question, _)) = &self.ui.question {
            let ecran = self.ui.ecran_visible((largeur, hauteur)).cotes();
            return champ_sous(&placer(question, typo, ecran, screen.scale), p.x, p.y);
        }
        // Une lecture, puis la roue, prennent toute la frappe : aucun autre champ ne la recevrait.
        if self.ui.lecture.is_some() {
            return false;
        }
        if self.ui.roue.is_some() {
            return self.endroit_de_la_roue((p.x, p.y), screen) == Some(Endroit::Code);
        }
        let dock = (&self.dock_manager, &self.store);
        self.dans_le_champ_de_l_onglet((p.x, p.y))
            || self.nombre_sous((x, y)).is_some()
            || crate::dock::clic::un_texte_s_ecrit_sous(dock, screen, p)
    }

    /// Le nombre d'un panneau sous ce point.
    pub(crate) fn nombre_sous(&self, (x, y): (f64, f64)) -> Option<crate::dock::champ::Champ> {
        let (x, y) = (x as f32, y as f32);
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let screen = self.screen_frame(largeur, hauteur);
        let (dock, typo) = ((&self.dock_manager, &self.store), &self.renderer.typography);
        crate::dock::champ::champ_sous(dock, typo, screen, Pointer { x, y }).map(|(c, _)| c)
    }

    /// Le champ qui reçoit la frappe.
    fn ou_l_on_ecrit(&self) -> Option<OuEcrire> {
        if (self.ui.question.as_ref()).is_some_and(|(q, _)| q.champ.is_some()) {
            return Some(OuEcrire::Question);
        }
        self.champ_tape().map(|(quoi, ..)| match quoi {
            Frappe::Discussion => OuEcrire::Discussion,
            _ => OuEcrire::Ligne,
        })
    }

    /// **Un champ tenu propose « Coller »** : le toucher s'achève — il ouvre le champ s'il ne l'était pas —, puis le menu paraît
    /// sous le doigt. Rien n'est copié : rien ne se propose. Rend `true` si un champ était là.
    pub(super) fn proposer_de_coller(&mut self, depart: (f64, f64)) -> bool {
        if self.ui.context_menu_at.is_some() || !self.un_champ_sous(depart) {
            return false;
        }
        if un_texte_est_copie() == Some(false) {
            return false;
        }
        self.rendre_ce_qui_attend();
        self.handle_mouse_up(MouseButton::Left);
        // Le doigt a tout dit : se lever ne fera plus rien.
        self.toucher.appui = None;
        self.toucher.bref = None;
        self.toucher.doigts.seul = false;
        crate::plateforme::doigt::sentir_l_appui();
        if let Some(ou) = self.ou_l_on_ecrit() {
            let ici = (depart.0 as f32, depart.1 as f32);
            self.ui.coller = Some((ici, self.le_champ(ou)));
        }
        self.sonder();
        true
    }

    /// **L'appui qui suit est au menu du champ** : sur « Coller », il colle ; ailleurs, il le ferme, et ne touche rien d'autre.
    /// Rend `true` si le menu était là.
    pub(crate) fn appuyer_sur_coller(&mut self) -> bool {
        let Some((ici, cible)) = self.ui.coller.take() else {
            return false;
        };
        let (largeur, hauteur) = self.taille_de_la_fenetre();
        let menu = layout_context_menu(
            &self.store,
            (&self.renderer.typography, &self.ui),
            (ici, Some(&MenuDesOnglets::Champ)),
            (largeur, hauteur),
            self.ui.scale_factor,
            true,
        );
        let p = self.pointer();
        if menu.is_some_and(|m| hit_context_menu(&m, p.x, p.y).is_some()) {
            // Le champ a pu se fermer, ou une autre question se poser : ce qu'on visait n'y est plus.
            let encore = self.ou_l_on_ecrit().map(|ou| self.le_champ(ou));
            if encore.as_ref() == Some(&cible) {
                self.coller_le_texte_dans(cible);
            }
        }
        self.sonder();
        true
    }
}
