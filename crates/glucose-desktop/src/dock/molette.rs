//! **🐞 111 — une seule loi de défilement des listes** : un cran de molette fait une rangée ; le
//! pavé tactile, une rangée par hauteur de rangée parcourue, et ce qui n'en fait pas une entière
//! attend le geste suivant (la loi de la palette, fiche 72). La palette, Domaines et la Time
//! Machine la prennent ; une liste qui viendra la prendra aussi. Chacune la sienne : ce que le
//! pavé a parcouru sur l'une ne se reporte pas sur une autre.

use winit::event::MouseScrollDelta;

/// Ce qu'une liste a reçu de la molette sans en faire une rangée entière.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Molette {
    reste: f64,
}

impl Molette {
    /// **Les rangées entières que ce défilement fait passer** — positives vers la fin de la
    /// liste —, une rangée haute de `pas` pixels d'écran.
    pub fn rangees(&mut self, delta: MouseScrollDelta, pas: f32) -> isize {
        let parcouru = match delta {
            MouseScrollDelta::LineDelta(_, y) => -f64::from(y),
            MouseScrollDelta::PixelDelta(p) if pas > 0.0 => -p.y / f64::from(pas),
            MouseScrollDelta::PixelDelta(_) => 0.0,
        };
        let tout = self.reste + parcouru;
        let entier = tout.trunc();
        self.reste = tout - entier;
        entier as isize
    }
}

/// Un cran de molette : `dy` lignes (positif : vers le haut de la liste).
#[cfg(test)]
pub fn cran(dy: f32) -> MouseScrollDelta {
    MouseScrollDelta::LineDelta(0.0, dy)
}

/// Ce que le pavé tactile parcourt d'un coup : `dy` pixels d'écran.
#[cfg(test)]
pub fn pave(dy: f64) -> MouseScrollDelta {
    MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(0.0, dy))
}
