//! **Les mouvements de la main, regroupés par image** (🐞 69, fiche 299). Une souris de jeu envoie
//! 500 à 1 000 mouvements par seconde ; une poussée à 7 ms chacun retarderait la poignée. Pendant un
//! redimensionnement, un mouvement ne fait que retenir la dernière position et demander une image :
//! la poussée se fait une fois, au début de l'image, sur cette position — comme les navigateurs
//! regroupent les événements du pointeur sur leur cadence d'image. Tout autre événement (le
//! relâchement compris) lit d'abord la position retenue : la boîte finale est celle de la main.

use crate::app::GlucoseApp;
use winit::dpi::PhysicalPosition;

impl GlucoseApp {
    /// Le pointeur a bougé : tenu par un redimensionnement, il attend l'image ; sinon, il se lit tout de suite.
    pub(crate) fn mouvement_de_la_main(&mut self, position: PhysicalPosition<f64>) {
        let tient_un_resize = self.resize_session.is_some()
            && !self.is_panning
            && self.draw_session.is_none()
            && self.bend_session.is_none();
        if tient_un_resize {
            self.boutons.mouvement_en_attente = Some((position.x, position.y));
            self.demander_une_image();
        } else {
            self.vider_le_mouvement();
            self.handle_cursor_moved(position);
        }
    }

    /// Lit le dernier mouvement retenu, s'il y en a un : une seule fois, quel que soit leur nombre.
    pub(crate) fn vider_le_mouvement(&mut self) {
        if let Some((x, y)) = self.boutons.mouvement_en_attente.take() {
            self.handle_cursor_moved(PhysicalPosition::new(x, y));
        }
    }
}
