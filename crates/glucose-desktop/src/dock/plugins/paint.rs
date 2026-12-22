//! Le dessin du panneau PLUGINS.

use super::{layout_plugins_panel, CE_QUE_C_EST, INSTALL_LABEL, MANAGE_LABEL};
use crate::dock::paint::{Brush, ButtonLook};
use crate::params::ScaledRect;
use crate::typography::Face;
use tiny_skia::PixmapMut;

pub fn render_plugins_panel(pixmap: &mut PixmapMut, brush: &Brush, frame: ScaledRect) {
    let layout = layout_plugins_panel(frame);
    brush.title(pixmap, frame, "PLUGINS");
    for (dit, y) in CE_QUE_C_EST.into_iter().zip(layout.lignes) {
        let ou = (layout.install_button.x, y);
        let encre = brush.theme.text_secondary;
        brush.text(pixmap, dit, ou, 10.5, encre, Face::Regular);
    }
    for (bouton, dit) in [
        (layout.install_button, INSTALL_LABEL),
        (layout.manage_button, MANAGE_LABEL),
    ] {
        brush.button(pixmap, bouton, dit, 11.0, ButtonLook::default());
    }
}
