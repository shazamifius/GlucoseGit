//! FORMULE-2 (fiche 246) — **une formule au milieu d'une phrase est un atome** : au repos, son
//! corps `$…$` est un seul bloc de la largeur du résultat, qu'aucune coupe de ligne ne traverse.
//!
//! Tout est en **corps** : la mesure faite à l'échelle du monde vaut à tous les zooms.

use super::{Face, Typography, LINE_FACTOR};
use crate::renderer::math::MathRenderer;
use glucose_core::text::{Span, SpanRole};

/// Une formule en ligne : le corps entre ses `$`, relatif au texte analysé, et sa boîte.
#[derive(Clone, Copy, Debug)]
struct Atome {
    start: usize,
    end: usize,
    largeur: f32,
    haut: f32,
    profondeur: f32,
}

/// Les formules d'un paragraphe ou d'une cellule — vide pendant l'édition (MODE-1).
#[derive(Debug, Default)]
pub(super) struct Atomes(
    Vec<Atome>,
    /// Le début des tranches d'une formule fausse, ses `$` compris.
    Vec<usize>,
);

impl Atomes {
    /// Mesure chaque formule de `spans`. **Une formule fausse n'est pas un atome** : ses `$`
    /// redeviennent du texte, et la phrase montre sa source telle qu'on l'a écrite — un LaTeX
    /// nu privé de ses signes ne dirait ni ce qu'il est ni ce qu'il faut corriger.
    pub(super) fn mesurer(math: &MathRenderer, texte: &str, spans: &mut [Span]) -> Self {
        let (mut atomes, mut fausses) = (Vec::new(), Vec::new());
        for i in 0..spans.len() {
            let s = spans[i];
            if s.role != SpanRole::Text || !s.emphasis.math() {
                continue;
            }
            match math.measure(&texte[s.start..s.end], glucose_math::Mode::Inline, 1.0) {
                Some((largeur, haut, profondeur)) => atomes.push(Atome {
                    start: s.start,
                    end: s.end,
                    largeur,
                    haut,
                    profondeur,
                }),
                None => {
                    fausses.push(s.start);
                    // Les signes d'une formule l'encadrent : la tranche d'avant, celle d'après.
                    for voisin in [i.checked_sub(1), Some(i + 1)].into_iter().flatten() {
                        if let Some(v) = spans.get_mut(voisin) {
                            v.role = SpanRole::Text;
                            fausses.push(v.start);
                        }
                    }
                }
            }
        }
        fausses.sort_unstable();
        debug_assert!(
            atomes.is_sorted_by_key(|a| a.start),
            "dans l'ordre du texte"
        );
        Self(atomes, fausses)
    }

    /// **Une formule plus large que sa place rapetisse jusqu'à y tenir** (FORMULE-11) : elle ne
    /// se coupe pas, et déborder de son nœud la poserait sur ses voisins. `place` en corps.
    pub(super) fn y_en_a(&self) -> bool {
        !self.0.is_empty()
    }

    pub(super) fn borner(&mut self, place: f32) {
        for a in &mut self.0 {
            if a.largeur > place && place > 0.0 {
                let k = place / a.largeur;
                (a.largeur, a.haut, a.profondeur) = (place, a.haut * k, a.profondeur * k);
            }
        }
    }

    /// La formule où tombe cet octet. **Par dichotomie** (🐞 585) : chaque lettre le demande, et dix mille formules sur une ligne
    /// s'y parcouraient une à une, une seconde au collage.
    fn autour(&self, at: usize) -> Option<&Atome> {
        let i = self.0.partition_point(|a| a.end <= at);
        self.0.get(i).filter(|a| a.start <= at)
    }

    /// La tranche qui commence à `start` est d'une formule fausse : elle se lit en rouge.
    pub(super) fn fausse(&self, start: usize) -> bool {
        self.1.binary_search(&start).is_ok()
    }

    /// La largeur, en corps, de la formule dont le corps commence à `start`.
    pub(super) fn largeur_a(&self, start: usize) -> Option<f32> {
        self.autour(start).map(|a| a.largeur)
    }

    /// Couper devant l'octet `at` trancherait une formule.
    pub(super) fn colle(&self, at: usize) -> bool {
        self.autour(at).is_some_and(|a| a.start < at)
    }

    /// L'avance de l'octet `at` : celle de sa lettre hors d'une formule ; dans une formule, toute
    /// sa largeur sur le premier octet et rien sur les suivants.
    pub(super) fn avance(
        &self,
        (typo, corps): (&Typography, f32),
        at: usize,
        (ch, face): (char, Option<Face>),
    ) -> f32 {
        let Some(face) = face else {
            return 0.0;
        };
        match self.autour(at) {
            Some(a) if a.start == at => a.largeur * corps,
            Some(_) => 0.0,
            None => typo.advance(ch, corps, face),
        }
    }

    /// **GRIS-1** : la largeur sans les blancs de fin et l'encre de `texte[s..e]`, une formule
    /// ayant le gris d'un texte de sa largeur.
    pub(super) fn gris(
        &self,
        outils: (&Typography, f32),
        texte: &str,
        (s, e): (usize, usize),
        face_de: impl Fn(usize) -> Option<Face>,
    ) -> (f32, f32) {
        let (typo, corps) = outils;
        let (mut avance, mut largeur) = (0.0f32, 0.0f32);
        for (i, ch) in crate::typography::signes::signes(&texte[s..e]) {
            let face = face_de(s + i);
            avance += self.avance(outils, s + i, (ch, face));
            if face.is_some() && !ch.is_whitespace() {
                largeur = avance;
            }
        }
        let lettres = crate::typography::signes::signes(&texte[s..e]).map(|(i, ch)| {
            let face = face_de(s + i).filter(|_| self.autour(s + i).is_none());
            (ch, face)
        });
        let formules: f32 = (self.0.iter())
            .filter(|a| s <= a.start && a.start < e)
            .map(|a| a.largeur * corps * corps * typo.densite(Face::Regular))
            .sum();
        (largeur, typo.gris(lettres, corps).1 + formules)
    }

    /// **Les rangs qu'une ligne `[s, e)` réserve au-dessus et au-dessous d'elle** pour ses
    /// formules hautes : la hauteur d'une carte reste un nombre de lignes. Une formule tient
    /// dans sa ligne tant qu'elle ne mord pas plus que la moitié de l'interligne chez sa voisine
    /// (la règle de [`super::place_d_une_formule`]).
    ///
    /// `taille` est le corps de la ligne en corps de la carte : un titre a ses lettres plus
    /// grandes dans des rangs qui, eux, ne grandissent pas.
    pub(super) fn rangs(&self, (s, e): (usize, usize), taille: f32) -> (usize, usize) {
        let marge = (LINE_FACTOR - 1.0) / 2.0;
        let ici = || self.0.iter().filter(|a| s <= a.start && a.start < e);
        let haut = ici().fold(0.0f32, |m, a| m.max(a.haut));
        let profondeur = ici().fold(0.0f32, |m, a| m.max(a.profondeur));
        // La ligne de base tombe un corps sous le haut de la ligne ; le reste est dessous.
        let en_rangs = |depasse: f32| (depasse.max(0.0) / LINE_FACTOR).ceil() as usize;
        (
            en_rangs((haut - 1.0) * taille - marge),
            en_rangs((1.0 + profondeur) * taille - LINE_FACTOR - marge),
        )
    }
}

#[cfg(test)]
mod tests;
