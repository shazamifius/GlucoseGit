//! **Les encres d'une ligne**, et celle que prend chacun de ses fragments.

use super::{ink_of, Fragment};
use crate::theme::{EncresDuCode, Theme};
use crate::typography::TextStyle;
use glucose_core::text::{BlockKind, SpanRole};

/// Les deux encres d'une ligne : celle de son texte, celle de ses signes.
///
/// Deux plutôt qu'une, parce qu'une ligne de formule colore ses `$` pendant l'édition selon
/// que la formule compile. Le gris des signes ordinaires ne dit rien ; le vert et le rouge
/// disent quelque chose, et ils le disent à l'endroit exact où l'auteur corrige.
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub text: tiny_skia::Color,
    pub marker: tiny_skia::Color,
    pub link: tiny_skia::Color,
    /// L'encre d'un passage qui brille (PASSAGE-2) : la teinte de sa carte.
    pub eclat: tiny_skia::Color,
    /// L'encre d'une formule fausse.
    pub erreur: tiny_skia::Color,
    /// L'encre du code, dans une phrase comme dans son bloc : jamais la couleur choisie (fiche 683).
    pub en_code: tiny_skia::Color,
    /// Celles des morceaux d'un script (CODE-4).
    pub code: EncresDuCode,
}

impl Ink {
    /// Les encres ordinaires d'un genre de bloc : son encre de texte, et le gris des signes.
    pub fn of(kind: BlockKind, theme: &Theme) -> Self {
        let text = ink_of(kind, theme);
        Self {
            text,
            marker: theme.card_marker,
            link: theme.link,
            eclat: text,
            erreur: theme.danger,
            en_code: text,
            code: theme.code,
        }
    }
}

/// Le style d'un fragment : son visage, son corps, son encre.
///
/// Un `` `code` `` dans une phrase garde l'encre de sa ligne : son fond et sa chasse fixe le détachent (comme dans la
/// référence). Dans un bloc de code, quatre morceaux ont la leur (CODE-4).
pub fn fragment_style(fragment: &Fragment, font: f32, ink: Ink) -> TextStyle {
    TextStyle {
        size: font,
        color: match fragment.role {
            // Un passage qui brille prend la teinte de sa carte, comme le `<mark>` de Tauri —
            // lien compris : c'est le passage qu'on désigne, plus le lien.
            SpanRole::Text if fragment.eclaire => ink.eclat,
            SpanRole::Text if fragment.fausse => ink.erreur,
            SpanRole::Marker => ink.marker,
            // Un lien porte sa propre couleur : c'est ce qui dit qu'il mène ailleurs, et le
            // trait sous lui n'en est que la confirmation.
            SpanRole::Text if fragment.emphasis.link() => ink.link,
            SpanRole::Text => match fragment.ton {
                Some(t) => ink.code.de(t),
                None if fragment.emphasis.code() => ink.en_code,
                None => ink.text,
            },
        },
        face: fragment.face(),
    }
}
