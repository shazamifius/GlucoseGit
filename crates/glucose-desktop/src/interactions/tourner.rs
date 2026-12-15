//! **Tourner sans touche** (🐞 128, la voie A du chef, 15/12) : la bande juste hors d'un coin d'une
//! image ou d'un groupe choisis tourne, comme dans PureRef, Figma ou Krita ; `Alt` + coin reste.
//! La bande vit dans le noyau, avec les poignées (`hit_priority::handles`) ; ici, ce que la main en
//! voit : la prise survolée, et la flèche courbe du curseur, que les curseurs du système n'ont pas.

use crate::app::GlucoseApp;
use crate::canvas::screen_to_world;
use crate::interactions::resize::Geste;
use glucose_core::hit_priority::PickKind;
use glucose_core::resize::Handle;
use winit::event_loop::ActiveEventLoop;
use winit::window::CustomCursor;

/// Le côté du curseur dessiné, en pixels.
const COTE: u16 = 32;

impl GlucoseApp {
    /// **La prise sous le pointeur hors de tout geste** — un coin ou un côté, et si l'appui y
    /// tournerait (la bande) ou changerait la taille (la poignée).
    pub(crate) fn prise_survolee(&self) -> Option<(Handle, bool)> {
        if self.mouse_pos.1 < self.ui.header_height() as f64
            || self.selection_box.is_some()
            || self.is_dragging_item
        {
            return None;
        }
        let vp = self.store.viewport();
        let (wx, wy) = screen_to_world(self.mouse_pos.0, self.mouse_pos.1, &vp);
        let prise = self
            .pick_candidate_at(wx, wy)
            .filter(|c| c.kind.est_une_prise())?;
        let coin = prise.corner.as_deref().and_then(Handle::parse)?;
        Some((coin, prise.kind == PickKind::Rotation))
    }

    /// Le coin qui tourne sous la main : tiré en tournant, ou survolé dans sa bande.
    pub(crate) fn coin_qui_tourne(&self) -> Option<Handle> {
        match &self.resize_session {
            Some(session) => (session.geste == Geste::Tourner).then_some(session.handle),
            None => self
                .prise_survolee()
                .filter(|(_, tourne)| *tourne)
                .map(|(c, _)| c),
        }
    }

    /// Dessine la flèche courbe et la confie au système, une fois, avec la fenêtre.
    pub(crate) fn preparer_le_curseur_tourner(&mut self, event_loop: &ActiveEventLoop) {
        let source = CustomCursor::from_rgba(fleche_courbe(), COTE, COTE, COTE / 2, COTE / 2);
        self.curseur.tourner = source.ok().map(|s| event_loop.create_custom_cursor(s));
    }
}

/// **La flèche courbe** : trois quarts de cercle et sa pointe, noirs bordés de blanc — lisible sur
/// une photo claire comme sur le fond sombre du canevas, monochrome comme l'interface.
pub(crate) fn fleche_courbe() -> Vec<u8> {
    let n = usize::from(COTE);
    let (c, r) = (f64::from(COTE) / 2.0, f64::from(COTE) * 0.28);
    // L'arc va de -45° à 225° (sens des aiguilles, y vers le bas) ; la pointe, à son bout.
    let (debut, fin) = (-45f64.to_radians(), 225f64.to_radians());
    let bout = (c + r * fin.cos(), c + r * fin.sin());
    let tangente = (-fin.sin(), fin.cos());
    let pointe = [
        (bout.0 + tangente.0 * 5.0, bout.1 + tangente.1 * 5.0),
        (bout.0 + fin.cos() * 5.0, bout.1 + fin.sin() * 5.0),
        (bout.0 - fin.cos() * 5.0, bout.1 - fin.sin() * 5.0),
    ];
    let mut rgba = vec![0u8; n * n * 4];
    for (i, px) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = ((i % n) as f64 + 0.5, (i / n) as f64 + 0.5);
        let mut angle = (y - c).atan2(x - c);
        if angle < debut {
            angle += std::f64::consts::TAU;
        }
        let sur_l_arc = (debut..=fin).contains(&angle);
        let d_arc = if sur_l_arc {
            (f64::hypot(x - c, y - c) - r).abs()
        } else {
            f64::MAX
        };
        let d = d_arc.min(distance_au_triangle((x, y), &pointe));
        let encre = match d {
            d if d <= 1.1 => [0, 0, 0, 255],
            d if d <= 2.4 => [255, 255, 255, 255],
            _ => [0, 0, 0, 0],
        };
        px.copy_from_slice(&encre);
    }
    rgba
}

/// 0 dans le triangle, sinon la distance à son bord le plus proche.
fn distance_au_triangle(p: (f64, f64), t: &[(f64, f64); 3]) -> f64 {
    let cote = |a: (f64, f64), b: (f64, f64)| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    let s = [cote(t[0], t[1]), cote(t[1], t[2]), cote(t[2], t[0])];
    if s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0) {
        return 0.0;
    }
    (0..3)
        .map(|i| segment(p, t[i], t[(i + 1) % 3]))
        .fold(f64::MAX, f64::min)
}

fn segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    f64::hypot(p.0 - (a.0 + t * dx), p.1 - (a.1 + t * dy))
}

#[cfg(test)]
mod tests;
