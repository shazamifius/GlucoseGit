//! Le cadre d'une image : ce qui l'entoure et que la sonde compare d'une image à l'autre.

use super::{Autour, Cadre, Vue};
use crate::renderer::Renderer;
use glucose_core::types::Board;

impl Cadre {
    pub(super) fn de(
        vue: &Vue<'_>,
        board: &Board,
        renderer: &Renderer,
        sous_vues: &[crate::renderer::reduites::SousVue],
    ) -> Self {
        let reduites = sous_vues
            .iter()
            .map(|s| {
                (
                    s.cadre.unwrap_or(u32::MAX),
                    s.echelle.to_bits(),
                    (s.decalage.0.to_bits(), s.decalage.1.to_bits()),
                )
            })
            .collect();
        let autour = Autour {
            tableau: board.id.clone(),
            fenetre: vue.fenetre,
            bande: vue.ui.header_height().to_bits(),
            theme: renderer.theme.clone(),
            focus: renderer.focus.membrane().map(str::to_owned),
            reduites,
            lecture: vue.ui.lecture.is_some(),
            choisies: (
                vue.ui.zones.choisie.clone(),
                vue.ui.storyboard.choisie.clone(),
            ),
            dessins: (
                board.zones.clone(),
                board.panels.clone(),
                board.storyboards.clone(),
            ),
            domaines: vue.store.project.domains.clone(),
            essais: vue.overlay.essais,
        };
        Self {
            vue: vue.store.viewport(),
            autour,
        }
    }
}
