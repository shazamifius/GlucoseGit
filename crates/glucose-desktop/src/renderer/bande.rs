//! **Le rendu de la bande des rideaux** (fiche 277, chantier B) : l'autre espace, vivant, dans un
//! tampon à la taille de la bande. Le second rendu (`tableau_cible`) a ses caches et son index ;
//! il ne rend qu'un tableau, sans repères, et n'attend jamais les images (la suivante les montrera).

use super::{Cadrage, Renderer};
use crate::params::SceneOverlay;
use crate::ui::UiState;
use glucose_core::smart_align::SnapGuides;
use glucose_core::store::Store;
use glucose_core::types::Viewport;
use tiny_skia::PixmapMut;

impl Renderer {
    /// Rend le tableau cible à cette vue. Rend **vrai** si plus aucune image n'est attendue :
    /// sinon le tampon est à refaire à l'image suivante.
    pub fn rendre_la_bande(
        &mut self,
        pixmap: &mut PixmapMut,
        store: &Store,
        ui: &UiState,
        vue: Viewport,
    ) -> bool {
        self.magasin.ouvrir();
        self.remettre_d_accord(store, (pixmap.width(), pixmap.height()));
        let guides = SnapGuides::default();
        let cadrage = Cadrage {
            vue: Some(vue),
            ..Cadrage::plein()
        }
        .sans_reperes();
        let overlay = SceneOverlay::sans_rien(&guides);
        self.rendre_la_region(pixmap, store, ui, overlay, 0.0, cadrage);
        self.magasin.fermer();
        self.magasin.en_travail() == 0
    }
}
