//! **Un post-it grandit pendant qu'on écrit** (536, fiche 706), vers le bas, par la loi des textes :
//! ce qui était dessous s'écarte, effacer le fait revenir, et rien ne descend sous la taille qu'une
//! main lui a donnée. Plus petit que son texte quand la saisie s'ouvre, il garde sa taille et défile.

use crate::app::GlucoseApp;
use crate::renderer::note::serre::hauteur_du_papier;
use glucose_core::geometry::Rect;
use glucose_core::types::Annotation;

impl GlucoseApp {
    /// **La hauteur que ce qu'on écrit demande à ce post-it**, écrite dans le geste ouvert. Rend faux
    /// si ce n'en est pas un ; `serre` et `plancher` : ceux de la saisie, comme pour un texte.
    pub(super) fn allonger_le_papier(
        &mut self,
        board: &str,
        id: &str,
        origines: &mut Vec<(String, Rect)>,
        (serre, plancher): (bool, Option<f64>),
    ) -> bool {
        let Some(ann) = self.store.project.annotation(board, id) else {
            return false;
        };
        let Annotation::Sticky {
            text,
            operator: None,
            ..
        } = ann
        else {
            return false;
        };
        let (Some(rect), texte) = (ann.rect(), text.clone()) else {
            return false;
        };
        if serre {
            return true;
        }
        let (texte, _) = self.texte_mesure(id, texte);
        if !origines.iter().any(|o| o.0 == id) {
            origines.push((id.to_string(), rect));
        }
        let origine = (origines.iter().find(|o| o.0 == id)).map_or(rect, |o| o.1);
        let plancher = plancher.map_or(origine.height, |p| p.min(origine.height));
        let typographie = &self.renderer.typography;
        let voulue = Rect {
            height: hauteur_du_papier(typographie, &texte, origine.width, plancher),
            ..origine
        };
        if voulue.height < origine.height {
            self.reprendre_les_departs(board, id, origines);
        }
        if voulue != rect && self.poussee.ecartee != Some((voulue, rect)) {
            self.en_glissant(board, |app| {
                let typographie = &app.renderer.typography;
                let hauteur_a = |l: f64| hauteur_du_papier(typographie, &texte, l, plancher);
                let boite =
                    (app.store).grandir_en_ecrivant(board, origines, id, voulue, &hauteur_a);
                app.poussee.ecartee = Some((voulue, boite));
            });
        }
        true
    }
}
