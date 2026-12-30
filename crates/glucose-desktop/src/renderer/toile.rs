//! **Où se posent un cadre et ses poignées** (🐞 443, fiche 630).
//!
//! Ils se peignaient dans la couche du dessus : dès qu'un nœud était choisi, elle portait quelque chose sur toute la hauteur de
//! ce nœud, et ces lignes repartaient vers la carte graphique, sur toute la largeur de l'écran, à chaque image.
//!
//! La géométrie n'est écrite qu'une fois, dans les dessins. La toile décide où elle va : des points au processeur, ou une forme
//! que la carte graphique pose. Un dessin à qui l'on ne prête pas de liste peint, comme avant : un oubli coûte du temps, jamais
//! un cadre.

use super::scale::{fill_crisp, on_pixel_grid};
use crate::portee::Portee;
use crate::present::formes_gpu::{Genre, Primitive, PARTOUT};
use glucose_core::membrane_forme::Arrondi;
use std::cell::RefCell;
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Rect, Stroke, Transform};

/// **Les cadres et les poignées de cette image**, dans l'ordre où ils se dessinent.
pub type Prises = RefCell<Vec<Primitive>>;

impl<'a> super::PaintKit<'a> {
    /// **Ce trousseau, qui confie les cadres** quand la couche du dessus se compose à part. Le voile d'une lecture les
    /// couvre : ils restent alors dessous, dans la couche.
    pub(super) fn confier(self, prises: &'a Prises, (couche, lit): (super::Couche, bool)) -> Self {
        let par_la_carte = !couche.porte_les_photos() && !lit;
        Self {
            prises: par_la_carte.then_some(prises),
            ..self
        }
    }
}

/// Des points où peindre et, sur la voie graphique, la liste de l'image.
pub(crate) struct Toile<'a, 'p> {
    pixmap: &'a mut PixmapMut<'p>,
    prises: Option<&'a Prises>,
}

/// Une toile qui peint.
impl<'a, 'p> From<&'a mut PixmapMut<'p>> for Toile<'a, 'p> {
    fn from(pixmap: &'a mut PixmapMut<'p>) -> Self {
        Self {
            pixmap,
            prises: None,
        }
    }
}

impl<'a, 'p> Toile<'a, 'p> {
    /// Une toile qui note dans `prises`, si l'image en a.
    pub fn du_choix(pixmap: &'a mut PixmapMut<'p>, prises: Option<&'a Prises>) -> Self {
        Self { pixmap, prises }
    }

    /// Un rectangle uni, sur la grille de pixels.
    pub fn rectangle(&mut self, rect: Rect, couleur: Color) {
        match self.prises {
            None => fill_crisp(self.pixmap, rect, couleur),
            Some(prises) => {
                if let Some(r) = on_pixel_grid(rect) {
                    let boite = (r.x(), r.y(), r.width(), r.height());
                    noter(prises, (boite, 0.0), 0.0, couleur);
                }
            }
        }
    }

    /// Le trait d'un rectangle aux coins de `rayon`, centré sur son bord.
    pub fn anneau(
        &mut self,
        (boite, rayon): ((f32, f32, f32, f32), f32),
        epaisseur: f32,
        couleur: Color,
    ) {
        if let Some(prises) = self.prises {
            return noter(prises, (boite, rayon), epaisseur / 2.0, couleur);
        }
        let (x, y, w, h) = boite;
        let chemin = if rayon > 0.0 {
            let mut trace = PathBuilder::new();
            super::push_rounded_rect(&mut trace, x, y, w, h, rayon);
            trace.finish()
        } else {
            Rect::from_xywh(x, y, w, h).map(PathBuilder::from_rect)
        };
        let Some(chemin) = chemin else { return };
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color(couleur);
        let trait_ = Stroke {
            width: epaisseur,
            ..Stroke::default()
        };
        self.pixmap
            .tracer(&chemin, &paint, &trait_, Transform::identity());
    }
}

fn noter(
    prises: &Prises,
    ((x, y, w, h), rayon): ((f32, f32, f32, f32), f32),
    demi: f32,
    couleur: Color,
) {
    let c = couleur.premultiply();
    prises.borrow_mut().push(Primitive {
        genre: Genre::Arrondi {
            forme: Arrondi::nouveau(x, y, w, h, rayon),
            demi,
        },
        couleur: [c.red(), c.green(), c.blue(), c.alpha()],
        rogne: PARTOUT,
    });
}

#[cfg(test)]
mod tests;
