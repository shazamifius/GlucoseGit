//! **La vignette et l'étoile d'un document** (RECENTS-3) : à gauche de sa ligne, ce qu'il montre ; à
//! droite, l'étoile qui l'épingle.
//!
//! Leurs places se déduisent de la rangée seule, vignette prête ou non : une ligne sans image reste
//! alignée avec les autres, et rien ne bouge quand l'image arrive. L'étoile prend toute la hauteur de
//! la rangée, en carré : la cible d'un doigt. Elle se voit toujours — un doigt ne survole pas.

use super::{cerner, dans, Placee, Rangee, Reponse, BOUTON, PAD};
use crate::portee::Portee;
use crate::theme::Theme;
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::Arc;
use tiny_skia::{
    Color, FillRule, Paint, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Stroke, Transform,
};

/// La part de la rangée que prend la vignette, en hauteur : un filet d'air au-dessus et en dessous.
const PART: f32 = 0.75;

/// Le creux d'une étoile régulière à cinq branches : le carré de l'inverse du nombre d'or.
const CREUX: f32 = 0.381_966;

/// **Une image prête à poser**, partagée : la question se copie à chaque lettre tapée, pas ses pixels.
#[derive(Clone)]
pub struct Image(Arc<Pixmap>);

impl Image {
    pub fn nouvelle(pixels: Pixmap) -> Self {
        Self(Arc::new(pixels))
    }

    pub(super) fn pixels(&self) -> &Pixmap {
        &self.0
    }

    /// Ses deux côtés, en pixels.
    pub fn taille(&self) -> (u32, u32) {
        (self.0.width(), self.0.height())
    }
}

/// La même image, et non deux images pareilles : comparer des pixels à chaque image coûterait.
impl PartialEq for Image {
    fn eq(&self, autre: &Self) -> bool {
        Arc::ptr_eq(&self.0, &autre.0)
    }
}

impl Eq for Image {}

/// Sa taille, jamais ses pixels : ce qu'elle montre ne va dans aucun journal.
impl std::fmt::Debug for Image {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image({:?})", self.taille())
    }
}

/// **Ce qu'une ligne de document porte de plus** : sa vignette, si elle est prête, et son épingle.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tuile {
    pub image: Option<Image>,
    pub epinglee: bool,
}

/// Le côté de la vignette dans une rangée de cette hauteur.
fn cote_dans(hauteur: f32) -> f32 {
    (hauteur * PART).round()
}

/// **Le côté d'une vignette à cette échelle**, en pixels : à cette taille, elle se pose telle quelle.
pub fn cote(echelle: f32) -> u32 {
    cote_dans(BOUTON * crate::theme::clamp_ui_scale(echelle)) as u32
}

/// La case de la vignette : à mi-marge du bord, au milieu de la hauteur.
fn case_de_l_image((x, y, _, h): Rangee) -> Rangee {
    let cote = cote_dans(h);
    let bord = PAD / 2.0 * h / BOUTON;
    (x + bord, y + (h - cote) / 2.0, cote, cote)
}

/// La case de l'étoile : un carré à droite, de la hauteur de la rangée.
fn case_de_l_etoile((x, y, w, h): Rangee) -> Rangee {
    (x + w - h, y, h, h)
}

/// **Ce qui reste au texte** entre la vignette et l'étoile ; la rangée entière sans elles.
pub(super) fn reserver(rangee: Rangee, tuile: Option<&Tuile>, marge: f32) -> Rangee {
    let (x, y, w, h) = rangee;
    if tuile.is_none() {
        return rangee;
    }
    let gauche = cote_dans(h);
    // Le texte garde sa marge de chaque côté : à droite, elle est prise sur la case de l'étoile.
    (x + gauche, y, w - gauche - (h - marge), h)
}

/// **L'étoile sous ce point**, dans la rangée qui le contient déjà.
pub(super) fn etoile_sous(
    p: &Placee,
    (rangee, _, reponse): &(Rangee, String, Reponse),
    px: f32,
) -> Option<Reponse> {
    let Reponse::Choix(rang) = *reponse else {
        return None;
    };
    let etoilee = (p.precisions.iter()).any(|(r, q)| r == reponse && q.tuile.is_some());
    (etoilee && px >= case_de_l_etoile(*rangee).0).then_some(Reponse::Epingler(rang))
}

/// **Dessine la vignette et l'étoile.** Sans vignette, rien : sa place reste.
pub(super) fn dessiner(
    pixmap: &mut PixmapMut,
    (rangee, tuile): (&Rangee, &Tuile),
    theme: &Theme,
    pointer: (f32, f32),
) {
    if let Some(Image(image)) = &tuile.image {
        let (x, y, cote, _) = case_de_l_image(*rangee);
        let (l, h) = (image.width() as f32, image.height() as f32);
        let (gauche, haut) = (
            (x + (cote - l) / 2.0).round(),
            (y + (cote - h) / 2.0).round(),
        );
        pixmap.poser(
            (gauche as i32, haut as i32),
            Pixmap::as_ref(image),
            &PixmapPaint::default(),
            Transform::identity(),
        );
        // Un tableau a presque la couleur de la carte : le filet dit où il finit.
        cerner(pixmap, (gauche, haut, l, h), 0.0, theme.border_medium);
    }
    let case = case_de_l_etoile(*rangee);
    let vive = tuile.epinglee || dans(case, pointer.0, pointer.1);
    let encre = if vive {
        theme.text_primary
    } else {
        theme.text_muted
    };
    etoile(pixmap, case, encre, tuile.epinglee);
}

/// Une étoile au milieu de cette case : pleine si le document est épinglé, au trait sinon.
fn etoile(pixmap: &mut PixmapMut, (x, y, w, h): Rangee, encre: Color, pleine: bool) {
    let (cx, cy, rayon) = (x + w / 2.0, y + h / 2.0, h / 5.0);
    let mut contour = PathBuilder::new();
    for i in 0..10_u8 {
        let angle = f32::from(i) * PI / 5.0 - FRAC_PI_2;
        let r = if i % 2 == 0 { rayon } else { rayon * CREUX };
        let (px, py) = (cx + r * angle.cos(), cy + r * angle.sin());
        if i == 0 {
            contour.move_to(px, py);
        } else {
            contour.line_to(px, py);
        }
    }
    contour.close();
    let Some(chemin) = contour.finish() else {
        return;
    };
    let mut paint = Paint {
        anti_alias: true,
        ..Default::default()
    };
    paint.set_color(encre);
    if pleine {
        pixmap.remplir(&chemin, &paint, FillRule::Winding, Transform::identity());
        return;
    }
    let trait_ = Stroke {
        width: (h / 32.0).max(1.0),
        ..Default::default()
    };
    pixmap.tracer(&chemin, &paint, &trait_, Transform::identity());
}

#[cfg(test)]
mod tests;
