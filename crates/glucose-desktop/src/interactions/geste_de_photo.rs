//! **Recadrer une photo, régler son opacité, sans touche tenue** (fiche 654).
//!
//! Les deux gestes existent : `Alt` + un côté, `Ctrl+Alt+Maj` + glisser. Un doigt n'a pas de clavier,
//! et rien ne les annonçait à la souris. Le menu **arme** l'un des deux pour les photos choisies :
//! le même glisser le fait alors sans touche.
//!
//! **Rien à désarmer** : l'état nomme les photos qu'il vise, et s'oublie à la première image où elles
//! ne sont plus le choix. En choisir d'autres, `Échap`, le geste retour y mettent fin sans le savoir,
//! et rechoisir la même photo ne le réarme pas.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::ui::UiState;
use glucose_core::store::Store;

/// Ce que le prochain glisser fait à la photo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GesteDePhoto {
    Recadrer,
    Opacite,
}

/// Un geste armé, et les photos qu'il vise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arme {
    geste: GesteDePhoto,
    photos: Vec<String>,
}

/// **Le geste armé**, s'il vaut encore.
pub(crate) fn arme(store: &Store, ui: &UiState) -> Option<GesteDePhoto> {
    (ui.geste_de_photo.as_ref())
        .filter(|a| !a.photos.is_empty() && a.photos[..] == store.selected_image_ids[..])
        .map(|a| a.geste)
}

impl GlucoseApp {
    pub(crate) fn geste_arme(&self) -> Option<GesteDePhoto> {
        arme(&self.store, &self.ui)
    }

    /// **Un geste dont les photos ne sont plus choisies s'oublie**, à chaque image.
    pub(crate) fn oublier_le_geste_perime(&mut self) {
        if self.geste_arme().is_none() {
            self.ui.geste_de_photo = None;
        }
    }

    /// **Arme ce geste, ou le désarme** s'il l'était déjà, et dit quoi tirer. Sans photo choisie qu'on
    /// puisse changer, rien.
    pub(crate) fn armer_la_photo(&mut self, geste: GesteDePhoto) {
        if !self.s_applique(Commande::ArmerLaPhoto(geste)) {
            return;
        }
        if self.geste_arme() == Some(geste) {
            self.ui.geste_de_photo = None;
        } else {
            self.ui.geste_de_photo = Some(Arme {
                geste,
                photos: self.store.selected_image_ids.to_vec(),
            });
            self.ui.show_toast_a_lire(match geste {
                GesteDePhoto::Recadrer => "Tire un côté de la photo",
                GesteDePhoto::Opacite => "Glisse sur la photo : à gauche, elle s'efface",
            });
        }
        self.sonder();
    }

    /// **Tourne les photos choisies d'un quart de tour**, d'un seul geste annulable.
    pub(crate) fn tourner_d_un_quart(&mut self) {
        let board = self.store.project.active_board_id.clone();
        let images = self.store.selected_image_ids.to_vec();
        self.store.begin_live_edit();
        self.store.tourner_les_images(&board, &images);
        self.store.end_live_edit();
        self.sonder();
    }
}

#[cfg(test)]
mod tests;
