//! **La souris s'arrête sur une icône muette** (fiche 523) : ce qui réveille [`crate::ui::nom_du_bouton`].

use crate::app::GlucoseApp;
use crate::ui::nom_du_bouton::muet_sous;
use std::time::Instant;

impl GlucoseApp {
    /// La souris a bougé dans la bande, ou en sort.
    pub(crate) fn suivre_le_nom_du_bouton(&mut self) {
        let sous = (!self.au_doigt())
            .then(|| {
                let taille = (self.taille_de_la_fenetre().0, self.store.nombre_d_images());
                let typo = &self.renderer.typography;
                muet_sous(&self.ui, typo, taille, self.pointer())
            })
            .flatten();
        let maintenant = Instant::now();
        if self.ui.nom_du_bouton.suivre(sous.as_ref(), maintenant) {
            self.sonder();
        }
    }

    /// La boucle se réveille quand la souris est restée assez longtemps.
    pub(crate) fn attente_du_nom_du_bouton(&mut self) -> Option<u64> {
        let reste = self.ui.nom_du_bouton.attente(Instant::now())?;
        if reste.is_zero() {
            self.ui.nom_du_bouton.parler();
            self.sonder();
            return None;
        }
        // Arrondi au-dessus : un réveil d'une milliseconde trop tôt en coûterait un second.
        Some(u64::try_from(reste.as_micros().div_ceil(1000)).unwrap_or(u64::MAX))
    }

    /// Il clique, ou la souris quitte la fenêtre : la bulle se tait.
    pub(crate) fn taire_le_nom_du_bouton(&mut self) {
        if self.ui.nom_du_bouton.taire() {
            self.sonder();
        }
    }
}

#[cfg(test)]
mod tests;
