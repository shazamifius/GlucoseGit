//! **Le dessin du « + »** (fiche 666) : un rond de l'interface et ses deux traits, à taille d'écran. Rien que des formes de
//! la toile : la carte graphique les pose comme les poignées.

use super::toile::Toile;
use super::PaintKit;
use crate::params::ViewPass;
use glucose_core::membrane_forme::Arrondi;
use glucose_core::plus::Plus;
use tiny_skia::{PixmapMut, Rect};

/// Le diamètre du rond, en pixels logiques : le côté d'une poignée, deux fois — il se lit, une poignée se devine.
pub(crate) const COTE: f32 = 18.0;
/// La longueur de chaque trait du signe, et son épaisseur.
const SIGNE: (f32, f32) = (8.0, 1.5);

/// Dessine ces « + », là où la main les prendra.
pub(super) fn dessiner(
    (kit, pass): (PaintKit<'_>, ViewPass<'_>),
    pixmap: &mut PixmapMut,
    plus: &[Plus],
) {
    let echelle = pass.echelle();
    let (cote, trait_) = (
        echelle.screen(COTE).round(),
        echelle.screen(1.0).round().max(1.0),
    );
    let (long, gros) = (echelle.screen(SIGNE.0), echelle.screen(SIGNE.1).max(1.0));
    let mut toile = Toile::du_choix(pixmap, kit.prises);
    for p in plus {
        let (x, y) = pass.vp.vers_l_ecran(p.centre);
        // Sur la grille : un rond posé entre deux pixels changeait de bord quand la vue défile.
        let (x, y) = ((x as f32).round(), (y as f32).round());
        let rond = |d: f32| Arrondi::nouveau(x - d / 2.0, y - d / 2.0, d, d, d / 2.0);
        toile.plein(rond(cote), kit.theme.handle_fill);
        toile.plein(rond(cote - 2.0 * trait_), kit.theme.bg_panel);
        let mut poser = |(l, h): (f32, f32), couleur| {
            let r = Rect::from_xywh(
                (x - l / 2.0).round(),
                (y - h / 2.0).round(),
                l.round(),
                h.round(),
            );
            if let Some(r) = r {
                toile.rectangle(r, couleur);
            }
        };
        poser((long, gros), kit.theme.handle_fill);
        poser((gros, long), kit.theme.handle_fill);
    }
}
