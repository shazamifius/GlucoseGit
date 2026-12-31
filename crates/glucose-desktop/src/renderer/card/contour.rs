//! **Le trait du contour d'un texte** (CONTOUR-1, fiches 707 § 7 et 709) : ce que [`glucose_core::types::Contour`] devient à l'écran.
//!
//! | contour | coins | trait | papier |
//! |---|---|---|---|
//! | rond | ronds | aucun, son halo le borde ; pâle, sans halo | oui |
//! | carré | vifs | plein | oui |
//! | pointillé | ronds | en tirets | oui |
//! | nu | — | aucun | non |
//!
//! **Le trait est dans la boîte**, contre son bord : ni la place, ni les flèches, ni les clics, ni la texture n'en savent rien. Le
//! papier, l'anneau, la bande d'une frappe et la découpe de la lueur lisent le même rayon ([`rayon`]) : aucun liseré entre eux.
//!
//! **Sans halo, la couleur choisie va au trait** : la lueur ne la montre plus, et une couleur qu'on ne voit pas serait un bouton qui
//! ment. Avec son halo, le trait reste gris : une seule chose est en couleur.

use super::{CardLayout, TextCard};
use crate::renderer::pass::Pass;
use crate::renderer::vectoriel::Vectoriel;
use glucose_core::couleur::Rgb;
use glucose_core::membrane_forme::{Arrondi, Bord as BordDeForme, Membrane, Pointille};
use glucose_core::types::{Contour, Tour};
use tiny_skia::Color;

/// L'épaisseur du trait et la longueur d'un tiret, en filets ([`CardLayout::border`]).
const TRAIT: f32 = 1.5;
const TIRET: f32 = 7.0;
/// Ce qui reste du trait quand il ne fait que tenir lieu de halo ; et d'un pointillé vu de loin, dont la moitié est du vide.
const PALE: f32 = 0.5;

/// **Ce qui entoure une carte** : son tour, et la couleur que son trait prend quand aucun halo ne la porte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct Bord {
    pub tour: Tour,
    pub couleur: Option<Rgb>,
}

/// **Le rayon des coins de ce contour**, en unités monde.
pub(in crate::renderer) fn rayon(contour: Contour) -> f32 {
    match contour {
        Contour::Carre => 0.0,
        Contour::Rond | Contour::Pointille | Contour::Nu => super::CORNER_RADIUS,
    }
}

impl CardLayout {
    /// La même carte, aux coins de ce contour. En unités monde : avant [`Self::scaled`].
    pub(in crate::renderer) fn au_contour(self, contour: Contour) -> Self {
        Self {
            radius: rayon(contour),
            ..self
        }
    }
}

/// Un trait prêt à se poser.
pub(super) struct Trait {
    /// Le milieu du trait.
    milieu: Arrondi,
    demi: f32,
    pointille: Option<Pointille>,
    couleur: Color,
}

/// **Le trait de cette carte à l'écran**, si son contour en a un. Sans papier, il n'y a rien à border. `detail` faux : vus de loin,
/// des tirets plus fins qu'un pixel scintilleraient ; il en reste un trait plus pâle.
pub(super) fn trait_de_la_carte(
    (ctx, detail): (&Pass, bool),
    at: (f32, f32),
    layout: &CardLayout,
    card: &TextCard,
) -> Option<Trait> {
    card.fond?;
    let Tour { contour, halo, .. } = card.bord.tour;
    let force = match contour {
        Contour::Carre | Contour::Pointille => 1.0,
        Contour::Rond if halo => return None,
        Contour::Rond if card.bord.couleur.is_some() => 1.0,
        Contour::Rond => PALE,
        Contour::Nu => return None,
    };
    let demi = au_soixante_quatrieme(TRAIT * layout.border / 2.0);
    let milieu = layout.forme(at).dilate(-demi);
    let en_tirets = contour == Contour::Pointille;
    let pointille = (en_tirets && detail).then(|| milieu.pointille_ferme(TIRET * layout.border));
    let force = if en_tirets && !detail {
        force * PALE
    } else {
        force
    };
    let mut couleur = match card.bord.couleur {
        Some((r, g, b)) => Color::from_rgba8(r, g, b, 255),
        None => ctx.theme.text_muted,
    };
    couleur.set_alpha(couleur.alpha() * force);
    Some(Trait {
        milieu,
        demi,
        pointille,
        couleur,
    })
}

/// Une demi-épaisseur sur une grille binaire : ajoutée à un bord posé au quart de pixel, la somme est exacte, et le trait tombe au
/// même endroit au bit près en place et dans une texture (`habit::forme_de_la_carte` dit pourquoi).
fn au_soixante_quatrieme(v: f32) -> f32 {
    (v * 64.0).round() / 64.0
}

impl Trait {
    /// Par la loi des membranes : le processeur le peint comme le papier.
    pub(super) fn membrane(&self) -> Membrane {
        let bord = BordDeForme {
            forme: self.milieu,
            demi_largeur: self.demi,
            pointille: self.pointille,
            alpha: self.couleur.alpha(),
        };
        let c = self.couleur;
        Membrane::trait_seul(bord, [c.red(), c.green(), c.blue()])
    }

    /// En formes : la carte graphique et l'export.
    pub(super) fn en_vecteurs<V: Vectoriel>(&self, v: &mut V) {
        match &self.pointille {
            Some(p) => v.anneau_en_tirets(self.milieu, self.demi, p.tiret, self.couleur),
            None => v.anneau(self.milieu, self.demi, self.couleur),
        }
    }
}

#[cfg(test)]
#[path = "contour_tests.rs"]
mod tests;
