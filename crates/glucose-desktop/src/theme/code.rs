//! **Les encres du code** (CODE-4, fiche 472) : du contenu, comme un lien ou une sélection — la chrome, elle, reste monochrome.
//!
//! Trois teintes à la clarté et à la vivacité du bleu d'un lien (Oklch, LIEN-BLEU-1) : aucune ne crie plus que l'autre, et aucune
//! n'est ce bleu, qui veut dire « mène ailleurs ». Un commentaire est gris, mais se lit : c'est la phrase qui explique le code.

use glucose_core::text::code::couleurs::Ton;
use tiny_skia::Color;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EncresDuCode {
    pub commentaire: Color,
    pub chaine: Color,
    pub nombre: Color,
    /// Les mots du langage.
    pub mot: Color,
}

impl EncresDuCode {
    /// Une seule encre : un papier qui a la sienne, comme un post-it.
    pub const fn unies(encre: Color) -> Self {
        Self {
            commentaire: encre,
            chaine: encre,
            nombre: encre,
            mot: encre,
        }
    }

    /// L'encre de ce ton.
    pub fn de(&self, ton: Ton) -> Color {
        match ton {
            Ton::Commentaire => self.commentaire,
            Ton::Chaine => self.chaine,
            Ton::Nombre => self.nombre,
            Ton::Mot => self.mot,
        }
    }
}
