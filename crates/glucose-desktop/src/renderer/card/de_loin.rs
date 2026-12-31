//! **Les nœuds vus de loin, peints en bandes** (fiche 283).
//!
//! Vu de loin, un nœud de texte n'est que des formes maison : son papier (la loi des membranes)
//! et le gris de ses lignes (des rectangles à la couverture exacte). Au zoom arrière, trois mille
//! nœuds les peignaient l'un après l'autre sur un seul fil — le premier poste de l'image ici,
//! presque à égalité avec les lueurs à deux cœurs.
//!
//! # Pourquoi c'est identique au bit près
//!
//! Chaque peintre maison calcule une ligne à sa hauteur dans l'image entière
//! ([`glucose_core::membrane_forme::peindre_la_bande`]) : un pixel ne dépend que de sa place et
//! de ce qui était dessous. Les traces se notent dans l'ordre des nœuds ; chaque bande les peint
//! toutes, dans cet ordre, sur ses seules lignes. Chaque pixel reçoit donc les mêmes compositions,
//! dans le même ordre, avec les mêmes nombres. `tiny-skia`, lui, découpe une forme coupée par le
//! bord de l'image autrement qu'entière — la couture du 🐞 54 : rien de ce qu'il peint n'entre ici.
//! Un nœud qui ne se réduit pas à des traces (estompé, des passages qui brillent, lisible de
//! près) fait d'abord peindre ce qui est noté, puis se peint lui-même, à son rang.

use super::{gris, habit, poser, TextCard};
use crate::renderer::pass::Pass;
use crate::typography::Trace;
use tiny_skia::PixmapMut;

/// **Les traces notées et pas encore peintes**, dans l'ordre où elles se composent.
#[derive(Default)]
pub(in crate::renderer) struct DeLoin {
    traces: Vec<Trace>,
}

impl DeLoin {
    /// Note la carte si elle se réduit à des traces, et la rend sinon : c'est à l'appelant de
    /// peindre ce qui est noté, puis elle.
    pub(in crate::renderer) fn noter<'c>(
        &mut self,
        ctx: &Pass,
        card: TextCard<'c>,
        presence: f32,
    ) -> Option<TextCard<'c>> {
        let maison = presence >= 1.0 && !ctx.scale.draws_detail() && card.eclaires.is_none();
        if !maison {
            return Some(card);
        }
        // Hors du cadre, il n'y a rien à peindre : rien à rendre non plus.
        let (text, layout, at) = poser(ctx, &card)?;
        // Serrée, ses seules lignes montrées (🐞 192 A).
        let text = super::defile::fenetree(&text, layout.fenetre);
        let habit = habit::habit_de_la_carte((ctx, false), at, &layout, &card);
        self.traces.extend(habit.map(Trace::Membrane));
        gris::formes_de_loin(ctx, at, (&layout, &text, &card), &mut |forme| {
            self.traces.push(Trace::de(forme));
        });
        None
    }

    /// Peint ce qui est noté, partagé en bandes, et l'oublie.
    pub(in crate::renderer) fn peindre(&mut self, pixmap: &mut PixmapMut) {
        if self.traces.is_empty() {
            return;
        }
        let (haut, bas) = lignes_touchees(&self.traces, pixmap.height());
        let touchees = u32::try_from(bas - haut).unwrap_or(0);
        let decoupe = crate::renderer::fils::decoupe(touchees);
        peindre_en(decoupe, pixmap, &self.traces);
        self.traces.clear();
    }
}

/// Les lignes de l'écran que les traces touchent, toutes ensemble : c'est cela qui se partage.
fn lignes_touchees(traces: &[Trace], hauteur: u32) -> (usize, usize) {
    let (haut, bas) = traces
        .iter()
        .map(Trace::lignes)
        .fold((f32::MAX, f32::MIN), |(h, b), (th, tb)| {
            (h.min(th), b.max(tb))
        });
    // `as usize` borne d'elle-même un négatif ou un `NaN` à zéro.
    let borne = |y: f32| (y as usize).min(hauteur as usize);
    (borne(haut.floor()), borne(bas.ceil()))
}

/// Peint `traces`, dans leur ordre, en `bandes` bandes taillées dans les lignes qu'elles
/// touchent, prises à mesure par au plus `fils` fils.
pub(super) fn peindre_en((bandes, fils): (usize, usize), pixmap: &mut PixmapMut, traces: &[Trace]) {
    let largeur = pixmap.width();
    let lignes = lignes_touchees(traces, pixmap.height());
    let (pixels, _) = pixmap.data_mut().as_chunks_mut::<4>();
    let decoupe = (bandes, fils);
    crate::renderer::fils::par_bandes(
        pixels,
        largeur as usize,
        lignes,
        decoupe,
        |bande, premiere| {
            for trace in traces {
                trace.peindre_la_bande(bande, (largeur, premiere as u32));
            }
        },
    );
}

#[cfg(test)]
mod tests;
