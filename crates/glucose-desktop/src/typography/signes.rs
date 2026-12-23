//! **Les signes d'un texte : ce qui se dessine d'un coup.** Une famille d'émojis, un drapeau, un pouce de
//! couleur sont écrits avec plusieurs caractères, et se dessinent d'un seul dessin.
//!
//! Glucose pose un caractère à la fois, sans moteur de mise en forme. La police des émojis donne donc à
//! chaque suite qu'elle sait dessiner un caractère à elle, d'usage privé ; [`signes`] le met à la place de
//! la suite. Mesurer, couper une ligne, cliquer, dessiner, exporter en SVG lisent tous un texte par ici :
//! ils ne peuvent pas se contredire sur la place d'une lettre.
//!
//! Un signe suivi du sélecteur « en émoji » (❤️) demande l'émoji, même là où le visage du texte a le sien :
//! il a aussi son caractère privé, que [`en_emoji`] relit.
//!
//! Une suite que la police ne connaît pas garde ses caractères, dessinés l'un après l'autre. Où une lettre
//! commence et finit est une règle d'Unicode, pas de police : [`glucose_core::text::lettre`].

use glucose_core::text::lettre::fin_de_lettre;
use std::borrow::Cow;
use std::sync::OnceLock;

/// Les suites que la police dessine, une par ligne, triées, sans sélecteur « en émoji » : la n-ième
/// répond au caractère `PREMIER + n`. Écrites avec la police par `outils/emojis/construire.py`.
const COMPOSES: &str = include_str!("../../assets/emojis-composes.txt");
/// Le premier caractère d'usage privé des suites ; le même dans `construire.py`.
const PREMIER: u32 = 0xF0000;
/// « En émoji » : il ne change pas le dessin, et chacun l'écrit ou l'oublie.
const SELECTEUR: char = '\u{FE0F}';
/// Un signe du premier plan d'Unicode, demandé en émoji : le même, un plan privé plus haut.
const EN_EMOJI: u32 = 0x10_0000;
/// Aucun caractère qui s'attache au précédent ne commence, en UTF-8, au-dessous de cet octet (U+0300).
const PREMIER_OCTET_QUI_S_ATTACHE: u8 = 0xCC;

fn composes() -> &'static [&'static str] {
    static LUES: OnceLock<Vec<&str>> = OnceLock::new();
    LUES.get_or_init(|| COMPOSES.lines().collect())
}

/// Le caractère qui dessine cette suite entière, si la police la connaît.
fn compose(suite: &str) -> Option<char> {
    let mut lettres = suite.chars();
    if let (Some(c), Some(SELECTEUR), None) = (lettres.next(), lettres.next(), lettres.next()) {
        return char::from_u32(EN_EMOJI + c as u32).filter(|_| (c as u32) < 0x1_0000);
    }
    let nue = match suite.contains(SELECTEUR) {
        true => Cow::Owned(suite.replace(SELECTEUR, "")),
        false => Cow::Borrowed(suite),
    };
    let rang = composes().binary_search(&&*nue).ok()?;
    char::from_u32(PREMIER + u32::try_from(rang).ok()?)
}

/// Le signe que ce caractère demande en émoji, s'il en est un ([`EN_EMOJI`]).
pub(super) fn en_emoji(c: char) -> Option<char> {
    char::from_u32((c as u32).checked_sub(EN_EMOJI)?)
}

/// Un caractère des plans privés écrit dans un texte ne prend pas le dessin d'une suite.
fn tel_quel(c: char) -> char {
    if c as u32 >= PREMIER {
        char::REPLACEMENT_CHARACTER
    } else {
        c
    }
}

/// **Les signes d'un texte**, chacun avec l'octet où il commence.
pub fn signes(texte: &str) -> Signes<'_> {
    Signes {
        texte,
        ou: 0,
        separes: 0,
    }
}

/// Voir [`signes`].
#[derive(Clone)]
pub struct Signes<'a> {
    texte: &'a str,
    ou: usize,
    /// Jusqu'ici, une suite que la police ne connaît pas : ses caractères vont un par un.
    separes: usize,
}

impl Iterator for Signes<'_> {
    type Item = (usize, char);

    fn next(&mut self) -> Option<(usize, char)> {
        let debut = self.ou;
        let c = self.texte.get(debut..)?.chars().next()?;
        self.ou += c.len_utf8();
        let suivant = self.texte.as_bytes().get(self.ou);
        let seul = suivant.is_none_or(|&o| o < PREMIER_OCTET_QUI_S_ATTACHE);
        if !seul && debut >= self.separes {
            let fin = fin_de_lettre(self.texte, debut);
            if fin > self.ou {
                if let Some(dessin) = compose(&self.texte[debut..fin]) {
                    self.ou = fin;
                    return Some((debut, dessin));
                }
                self.separes = fin;
            }
        }
        Some((debut, tel_quel(c)))
    }
}

#[cfg(test)]
mod tests;
