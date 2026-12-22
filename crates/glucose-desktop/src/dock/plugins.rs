//! Le panneau PLUGINS : installer une interface posée sur GitHub, mettre à jour ou retirer celles d'ici.
//!
//! **Il ne montre que ce qui marche.** L'IA locale, son moteur et ses réglages y reviendront avec ce qui les fait
//! marcher : un bouton qui ne règle rien promet ce qui n'existe pas.

use super::WidgetRect;
use crate::params::{Pointer, ScaledRect};

pub mod paint;

/// Ce qu'est un plugin, en deux lignes qui tiennent dans la largeur du panneau.
pub const CE_QUE_C_EST: [&str; 2] = [
    "Une interface faite par d'autres : raccourcis, couleurs,",
    "tiroirs. Aucun programme ne s'exécute.",
];
/// Le bouton qui installe un preset posé sur GitHub.
pub const INSTALL_LABEL: &str = "Installer un plugin…";
/// Le bouton qui liste les plugins installés : les mettre à jour, les retirer.
pub const MANAGE_LABEL: &str = "Plugins installés…";

#[derive(Debug, Clone)]
pub struct PluginsPanelLayout {
    /// Le haut de chaque ligne de [`CE_QUE_C_EST`].
    pub lignes: [f32; 2],
    pub install_button: WidgetRect,
    pub manage_button: WidgetRect,
}

/// La géométrie du panneau — la seule, lue par le dessin et par le clic.
pub fn layout_plugins_panel(frame: ScaledRect) -> PluginsPanelLayout {
    let s = crate::theme::clamp_ui_scale(frame.scale);
    let bouton = |y: f32| {
        let marge = 14.0 * s;
        WidgetRect::new(
            frame.x + marge,
            frame.y + y * s,
            frame.w - 2.0 * marge,
            24.0 * s,
        )
    };
    PluginsPanelLayout {
        lignes: [38.0, 53.0].map(|y| frame.y + y * s),
        install_button: bouton(78.0),
        manage_button: bouton(108.0),
    }
}

/// **La hauteur du panneau** (TIROIR-2), sans sa poignée : le bas de son dernier bouton, plus la marge de ses côtés.
pub fn hauteur_naturelle(largeur: f32, s: f32) -> f32 {
    let layout = layout_plugins_panel(ScaledRect {
        x: 0.0,
        y: 0.0,
        w: largeur,
        h: 0.0,
        scale: s,
    });
    let dernier = layout.manage_button;
    dernier.y + dernier.h + 14.0 * crate::theme::clamp_ui_scale(s)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginsClick {
    Handled,
    InstallRequested,
    ManageRequested,
}

pub fn click_plugins_panel(layout: &PluginsPanelLayout, pointer: Pointer) -> PluginsClick {
    let hit = |r: &WidgetRect| r.contains(pointer.x, pointer.y);
    if hit(&layout.install_button) {
        PluginsClick::InstallRequested
    } else if hit(&layout.manage_button) {
        PluginsClick::ManageRequested
    } else {
        PluginsClick::Handled
    }
}
