//! **Un doigt parti du bord attend de savoir à qui il est** (🐞 249).
//!
//! Le geste retour d'Android part du bord de l'écran, mais l'application reçoit d'abord l'appui : il
//! n'est annulé qu'une fois le geste reconnu. Glucose agissait dès l'appui — outil en main, revenir
//! posait un post-it sous le doigt ; en écrivant, cela lâchait aussi ce qui était choisi.
//!
//! Dans la bande que le système se réserve (il en dit la largeur ; zéro quand le retour est un bouton),
//! l'appui est donc retenu : annulé, il n'a jamais eu lieu ; levé, c'était un toucher ; parti plus loin
//! que la bande n'est large, il est à Glucose, qui le reprend de son départ.

use crate::app::GlucoseApp;
use winit::event::TouchPhase;

/// Le doigt retenu, et où il s'est posé.
#[derive(Debug, Clone, Copy)]
pub(super) struct Retenu {
    id: u64,
    depart: (f64, f64),
}

impl GlucoseApp {
    /// Rend `true` si ce doigt attend encore, ou n'a jamais été à Glucose.
    pub(super) fn retenir_au_bord(&mut self, id: u64, phase: TouchPhase, ici: (f64, f64)) -> bool {
        let Some(r) = self.toucher.au_bord else {
            let seul = self.toucher.doigts.nombre() == 0;
            let retenu = phase == TouchPhase::Started && seul && self.bande_du_bord(ici).is_some();
            self.toucher.au_bord = retenu.then_some(Retenu { id, depart: ici });
            return retenu;
        };
        if r.id == id {
            let (dx, dy) = (ici.0 - r.depart.0, ici.1 - r.depart.1);
            let bande = self.bande_du_bord(r.depart).unwrap_or_default();
            match phase {
                TouchPhase::Cancelled => {
                    self.toucher.au_bord = None;
                    return true;
                }
                TouchPhase::Moved if dx.hypot(dy) <= bande => return true,
                _ => {}
            }
        }
        // À lui, ou un autre doigt se pose : ce qui était retenu a lieu, d'où il est parti.
        self.toucher.au_bord = None;
        self.poser_un_doigt(r.id, r.depart);
        false
    }

    /// La largeur de la bande où ce point tombe, s'il tombe dans une.
    fn bande_du_bord(&self, (x, _): (f64, f64)) -> Option<f64> {
        let (gauche, droite) = self.ui.marges.gestes;
        let largeur = f64::from(self.taille_de_la_fenetre().0);
        if x < f64::from(gauche) {
            return Some(f64::from(gauche));
        }
        (x >= largeur - f64::from(droite)).then_some(f64::from(droite))
    }
}

#[cfg(test)]
mod tests;
