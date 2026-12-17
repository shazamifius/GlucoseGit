//! **ZOOM-CLAVIER — zoomer au clavier** (fiche 222) : « Zoomer » (`Ctrl+=`, `Ctrl++`),
//! « Dézoomer » (`Ctrl+-`, `Ctrl+)` — la touche voisine du 0 sur un clavier français, là où le
//! QWERTY a son `-`), « Zoom à 100 % » (`Ctrl+0`) : les touches des navigateurs, d'Excalidraw et
//! de PureRef.
//!
//! **Un appui vaut un cran de molette** ([`OCTAVES_PAR_CRAN`]) et prend son chemin
//! (`elan.placer_zoom`), autour du même point ([`GlucoseApp::ancre_du_zoom`] : le curseur sur la
//! fenêtre, sinon le centre) : aucun nombre de plus, et ce que la molette sait — se fondre en une
//! image, se défaire par `Alt+Z` (RETOUR-2) — le clavier le sait aussi. **100 %**, un pixel d'une
//! photo pour un pixel de l'écran (`zoom_logique` = 1), se rejoint par le vol, comme « Tout
//! cadrer » : un départ, que `Alt+Z` défait.

use super::pan_zoom::{OCTAVES_PAR_CRAN, WHEEL_SCALE_RANGE};
use crate::app::GlucoseApp;
use glucose_core::types::Viewport;

/// **Ce qu'un zoom au clavier demande.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Zoom {
    Plus,
    Moins,
    Cent,
}

impl GlucoseApp {
    /// **Zoome au clavier**, autour de là où la molette zoomerait.
    pub(crate) fn zoomer_au_clavier(&mut self, zoom: Zoom) {
        // Un vol vers la vue d'où l'on part, ou un cran que l'échelle refuse, ne ferait rien.
        if !self.le_zoom_changerait(zoom) {
            return;
        }
        // Un vol est une intention passée : le geste présent la remplace, comme à la molette.
        self.vol.poser();
        let ancre = self.ancre_du_zoom();
        match zoom {
            Zoom::Plus => self.elan.placer_zoom(OCTAVES_PAR_CRAN, ancre),
            Zoom::Moins => self.elan.placer_zoom(-OCTAVES_PAR_CRAN, ancre),
            Zoom::Cent => {
                let mut cible = self.store.viewport();
                let facteur =
                    self.densite() / glucose_core::types::Viewport::echelle_admise(cible.scale);
                cible.zoom_at(facteur, ancre.0, ancre.1, Viewport::SCALE_RANGE);
                self.vol.voler_vers(cible);
            }
        }
        self.sonder();
    }

    /// **Le zoom changerait-il la vue ?** Au bout de l'échelle de la molette, ou déjà à 100 %, il
    /// ne ferait rien : la palette ne le propose pas (APPLIQUE-1).
    pub(crate) fn le_zoom_changerait(&self, zoom: Zoom) -> bool {
        let (min, max) = WHEEL_SCALE_RANGE;
        let echelle = self.store.viewport().scale;
        match zoom {
            Zoom::Plus => echelle < max,
            Zoom::Moins => echelle > min,
            Zoom::Cent => (self.zoom_logique() - 1.0).abs() > 1e-9,
        }
    }
}

#[cfg(test)]
#[path = "zoom_clavier_tests.rs"]
mod tests;
