//! **Les rails d'une recherche** (fiche 270) : à gauche de chaque résultat, une colonne par membrane
//! qui le contient, de la plus lointaine à la plus proche, dans la couleur de la membrane. Le trait
//! monte tant que la membrane continue ; il commence par un point, et s'arrête au milieu de la
//! rangée où elle finit — un blanc sépare deux membranes de même couleur.

use super::Rangee;
use tiny_skia::{Color, PixmapMut, Rect};

/// Une membrane, vue depuis une rangée.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rail {
    pub couleur: (u8, u8, u8),
    /// La membrane commence à cette rangée (un point, et le trait part du milieu).
    pub commence: bool,
    /// Elle finit à cette rangée (le trait s'arrête au milieu).
    pub finit: bool,
    /// Une colonne laissée vide, pour que les noms de la page s'alignent.
    pub vide: bool,
}

/// La largeur d'une colonne de rails : un peu plus que le corps du texte.
pub(super) fn pas(corps: f32) -> f32 {
    (corps * 0.9).round()
}

/// **Dessine les rails d'une rangée**, à partir de son bord gauche.
pub(super) fn dessiner(pixmap: &mut PixmapMut, rails: &[Rail], rangee: &Rangee, corps: f32) {
    let (x, y, _, h) = *rangee;
    let pas = pas(corps);
    let epais = (corps / 6.0).round().max(2.0);
    let milieu = y + h / 2.0;
    for (k, r) in rails.iter().enumerate() {
        if r.vide {
            continue;
        }
        let (rouge, vert, bleu) = r.couleur;
        let couleur = Color::from_rgba8(rouge, vert, bleu, 255);
        let centre = x + pas * (k as f32 + 0.5);
        let (haut, bas) = (
            if r.commence { milieu } else { y },
            if r.finit { milieu } else { y + h },
        );
        let mut poser = |a: f32, b: f32, c: f32, d: f32| {
            if let Some(rect) = Rect::from_xywh(a, b, c, d) {
                crate::renderer::scale::fill_crisp(pixmap, rect, couleur);
            }
        };
        poser(centre - epais / 2.0, haut, epais, (bas - haut).max(0.0));
        if r.commence {
            let d = epais * 2.5;
            poser(centre - d / 2.0, milieu - d / 2.0, d, d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    fn plein(p: &Pixmap, x: u32, y: u32) -> bool {
        p.pixel(x, y).is_some_and(|c| c.alpha() > 0)
    }

    /// **RAILS-1** : le trait traverse la rangée tant que la membrane continue ; il commence au milieu
    /// (avec son point) et s'arrête au milieu ; chaque profondeur a sa colonne.
    #[test]
    fn rails_1_le_trait_commence_et_finit_au_milieu() {
        let corps = 20.0;
        let pas = pas(corps);
        let rangee: Rangee = (0.0, 40.0, 300.0, 40.0);
        let rail = |commence, finit| Rail {
            couleur: (200, 160, 0),
            commence,
            finit,
            vide: false,
        };
        let col = |k: u32| (pas * (k as f32 + 0.5)) as u32;
        let mut p = Pixmap::new(300, 120).unwrap();
        dessiner(
            &mut p.as_mut(),
            &[
                rail(false, false),
                rail(true, true),
                Rail {
                    vide: true,
                    ..rail(false, false)
                },
            ],
            &rangee,
            corps,
        );
        // Colonne 0 : continue, haut et bas de la rangée pleins.
        assert!(plein(&p, col(0), 41) && plein(&p, col(0), 78));
        // Colonne 1 : commence et finit au milieu — vide en haut et en bas, plein au milieu (le point).
        assert!(!plein(&p, col(1), 41) && !plein(&p, col(1), 78));
        assert!(plein(&p, col(1), 60));
        // La troisième colonne est vide : elle prend sa place, sans rien dessiner.
        assert!(!plein(&p, col(2), 60));
    }
}
