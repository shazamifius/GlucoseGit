//! **La couleur choisie, en encre** (fiche 683) : sans papier, un texte n'a plus de lueur où montrer la couleur qu'on lui a choisie. Ses
//! mots la prennent, comme les quatre couleurs d'un stylo, éclaircie ou assombrie jusqu'à se lire ([`glucose_core::couleur::encre`]).
//!
//! # Une couleur choisie, une encre, où que soit le texte
//!
//! Elle se lit sur **tout ce qu'un texte nu peut avoir sous lui** : le canevas, son papier quand il le garde, et le corps d'une membrane
//! de n'importe quelle couleur. Une membrane n'est que son voile sur le canevas ; ses deux tons extrêmes, celui d'une blanche et celui
//! d'une noire, bornent tous les autres. Chercher la membrane que chaque texte a sous lui aurait donné deux bleus pour un même bleu
//! choisi, une encre qui change quand on glisse le texte, et une question à l'index par texte.
//!
//! La couleur que l'IA donne n'est pas une encre : elle dit une parenté, elle ne se choisit pas.

use super::contour::Bord;
use super::TextCard;
use crate::renderer::richtext::ink_of;
use crate::renderer::scene::membranes::ton_du_corps;
use crate::theme::Theme;
use glucose_core::couleur::Rgb;
use glucose_core::text::BlockKind;
use tiny_skia::Color;

/// Ce qu'un texte nu peut avoir sous lui, dans ce thème.
pub(crate) type Fonds = [Rgb; 4];

/// **Tout ce qu'un texte nu peut avoir sous lui** : le canevas, le papier, et les deux tons extrêmes d'une membrane.
pub(super) fn fonds_du(theme: &Theme) -> Fonds {
    let octets = |c: Color| {
        let c = c.to_color_u8();
        (c.red(), c.green(), c.blue())
    };
    let c = theme.bg_canvas;
    let membrane = |teinte: f32| {
        let [r, g, b] = ton_du_corps([c.red(), c.green(), c.blue()], [teinte; 3]);
        octets(Color::from_rgba(r, g, b, 1.0).unwrap_or(c))
    };
    [
        octets(c),
        octets(theme.card_paper),
        membrane(1.0),
        membrane(0.0),
    ]
}

/// **Les couleurs d'un texte** : sa teinte, que ses puces et sa barre de citation portent, l'encre de ses mots s'il en a une à lui,
/// et ce qui l'entoure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Couleurs {
    pub teinte: Rgb,
    pub encre: Option<Rgb>,
    /// Son contour, et la couleur que son trait prend sans halo (CONTOUR-1).
    pub bord: Bord,
}

impl From<Rgb> for Couleurs {
    fn from(teinte: Rgb) -> Self {
        Self {
            teinte,
            encre: None,
            bord: Bord::default(),
        }
    }
}

impl TextCard<'_> {
    /// L'encre des mots d'un bloc de ce genre : la couleur choisie, ou celle du thème. Du code garde la sienne.
    pub(super) fn encre_de(&self, genre: BlockKind, theme: &Theme) -> Color {
        match self.encre {
            Some((r, g, b)) if genre != BlockKind::Code => Color::from_rgba8(r, g, b, 255),
            _ => ink_of(genre, theme),
        }
    }
}

#[cfg(test)]
#[path = "encre_tests.rs"]
mod tests;
