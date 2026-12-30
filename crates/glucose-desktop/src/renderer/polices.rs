//! **Les polices d'un rendu, prêtées à un autre** (fiche 277, bande vivante) : lire les polices
//! coûtait 33 à 54 ms à la première image du second rendu ; ici, un `Arc` chacune.

use super::{math, Renderer};
use crate::typography::Typography;

/// Ce qu'un rendu prête à un autre pour ne pas relire les polices.
#[derive(Clone)]
pub struct PolicesDuRendu {
    pub(super) typographie: crate::typography::PolicesPartagees,
    pub(super) formules: math::FontesMath,
}

impl PolicesDuRendu {
    /// De quoi mesurer un texte, sans le reste d'un rendu.
    pub(super) fn de_quoi_mesurer(self) -> (Typography, math::MathRenderer) {
        (
            Typography::avec_les_polices(self.typographie),
            math::MathRenderer::avec_les_fontes(self.formules),
        )
    }

    /// Ce sont les mêmes polices (texte et formules), pas deux lectures.
    pub fn sont_les_memes(&self, autres: &Self) -> bool {
        self.typographie.sont_les_memes(&autres.typographie)
            && std::sync::Arc::ptr_eq(&self.formules, &autres.formules)
    }
}

impl Renderer {
    /// **Un rendu sur les polices d'un autre** — la bande des rideaux (fiche 277) : lire les
    /// polices coûtait 33 à 54 ms à la première image de la bande ; ici, un `Arc` chacune.
    pub fn avec_les_polices(polices: PolicesDuRendu) -> Self {
        Self::assembler(
            Typography::avec_les_polices(polices.typographie),
            math::MathRenderer::avec_les_fontes(polices.formules),
        )
    }

    /// Les polices de ce rendu, à prêter.
    pub fn polices_a_partager(&self) -> PolicesDuRendu {
        PolicesDuRendu {
            typographie: self.typography.polices_a_partager(),
            formules: self.math.fontes_a_partager(),
        }
    }
}
