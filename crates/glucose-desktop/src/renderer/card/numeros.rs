//! **Le numéro d'une ligne de script, dans la marge de la carte** (CODE-3, fiche 470).
//!
//! La marge existe déjà : le code ne bouge pas, la carte ne change ni de largeur ni de hauteur, et un clic, une sélection,
//! une coupe tombent où ils tombaient. Le numéro n'est pas du texte : il ne se choisit ni ne se copie.

use super::ornament::{ordinal_label, ORDINAL_MAX};
use super::CardLayout;
use crate::renderer::pass::Pass;
use crate::renderer::richtext::{emphasis_of, font_of, TextLayout, VisualLine};
use crate::typography::{Face, TextStyle, LETTRE_LISIBLE};
use glucose_core::text::BlockKind;

/// **Le numéro de cette ligne**, son coin et son style, cadré à droite contre le code — rien si elle n'en a pas, ou s'il ne se lirait pas.
///
/// Le même corps pour tout le script, celui du petit texte ; il ne rétrécit que si le plus grand numéro ne tient pas dans la
/// marge, une espace de chaque côté.
pub(super) fn numero_de_ligne<'b>(
    ctx: &Pass,
    (gauche, y): (f32, f32),
    layout: &CardLayout,
    (text, line): (&TextLayout, &VisualLine),
    buf: &'b mut [u8; ORDINAL_MAX],
) -> Option<(&'b str, (f32, f32), TextStyle)> {
    if line.numero == 0 {
        return None;
    }
    let face = Face::from(emphasis_of(BlockKind::Code));
    // Une chasse fixe : un signe vaut l'autre.
    let chasse = ctx.typography.advance('0', 1.0, face);
    let place = (text.numeros.ilog10() + 1 + 2) as f32 * chasse;
    let corps = font_of(BlockKind::Small, layout.font).min(layout.pad_x / place);
    // Trop petit pour se lire, il n'apprend rien : la marge reste vide, sur toutes les voies.
    if corps < LETTRE_LISIBLE {
        return None;
    }
    let label = ordinal_label(line.numero, buf).trim_end_matches('.');
    let x = gauche - (label.len() + 1) as f32 * chasse * corps;
    let style = TextStyle {
        size: corps,
        color: ctx.theme.card_marker,
        face,
    };
    // La même ligne de base que le code, dont le corps est plus grand.
    Some((label, (x, y + layout.font - corps), style))
}

#[cfg(test)]
mod tests;
