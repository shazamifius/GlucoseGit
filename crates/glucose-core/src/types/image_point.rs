//! **PIPETTE-4 — d'un point du monde au point de l'image qu'il touche** (fiche 234) : ce que la
//! pipette lira, pixel exact, à la place de la moyenne. C'est le dessin refait à l'envers : défaire
//! la rotation autour du centre, défaire le miroir (qui retourne la boîte, avant la rotation),
//! puis replacer la fenêtre visible dans la source entière (le recadrage, en fractions).

use super::BoardImage;

impl BoardImage {
    /// **Le point de la SOURCE entière que le monde `(wx, wy)` touche**, en fractions `[0, 1]` de
    /// sa largeur et de sa hauteur — ou `None` hors de la boîte tournée. Indépendant de la
    /// définition de la photo : le texel se lit ensuite dans n'importe quel niveau de la pyramide.
    pub fn point_de_la_source(&self, wx: f64, wy: f64) -> Option<(f64, f64)> {
        if self.width <= 0.0 || self.height <= 0.0 {
            return None;
        }
        let (dx, dy) = (wx - self.x, wy - self.y);
        let (c, s) = (self.rotation.cos(), self.rotation.sin());
        // La rotation inverse : R(-θ).
        let (lx, ly) = (dx * c + dy * s, -dx * s + dy * c);
        let (mut u, v) = (lx / self.width + 0.5, ly / self.height + 0.5);
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
            return None;
        }
        if self.miroir {
            u = 1.0 - u;
        }
        let (gauche, haut, _, _) = self.crop.marges();
        Some((
            gauche + u * self.crop.largeur_visible(),
            haut + v * self.crop.hauteur_visible(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Recadrage;

    fn image() -> BoardImage {
        BoardImage::new("img-1", 100.0, 50.0, 200.0, 100.0)
    }

    fn proche(a: Option<(f64, f64)>, b: (f64, f64)) {
        let (u, v) = a.expect("un point");
        assert!(
            (u - b.0).abs() < 1e-9 && (v - b.1).abs() < 1e-9,
            "{u},{v} ≠ {b:?}"
        );
    }

    #[test]
    fn le_centre_est_au_milieu_et_le_coin_au_coin() {
        let i = image();
        proche(i.point_de_la_source(100.0, 50.0), (0.5, 0.5));
        proche(i.point_de_la_source(0.0, 0.0), (0.0, 0.0));
        proche(i.point_de_la_source(200.0, 100.0), (1.0, 1.0));
        assert_eq!(i.point_de_la_source(201.0, 50.0), None, "hors de la boîte");
    }

    #[test]
    fn tournee_d_un_quart_le_haut_de_l_image_est_a_droite() {
        let mut i = image();
        i.rotation = std::f64::consts::FRAC_PI_2;
        // Le haut du milieu de l'image (u 0,5 ; v 0) est, une fois tournée, à droite du centre.
        proche(i.point_de_la_source(100.0 + 50.0, 50.0), (0.5, 0.0));
        proche(i.point_de_la_source(100.0 - 50.0, 50.0), (0.5, 1.0));
    }

    #[test]
    fn le_miroir_retourne_de_gauche_a_droite() {
        let mut i = image();
        i.miroir = true;
        proche(i.point_de_la_source(0.0, 50.0), (1.0, 0.5));
        proche(i.point_de_la_source(200.0, 50.0), (0.0, 0.5));
    }

    #[test]
    fn le_recadrage_replace_la_fenetre_dans_la_source() {
        let mut i = image();
        i.crop = Recadrage::depuis_les_marges(0.2, 0.1, 0.2, 0.3);
        // Coin haut-gauche de la boîte = coin haut-gauche de la fenêtre ; coin bas-droit idem.
        proche(i.point_de_la_source(0.0, 0.0), (0.2, 0.1));
        proche(i.point_de_la_source(200.0, 100.0), (0.8, 0.7));
    }
}
