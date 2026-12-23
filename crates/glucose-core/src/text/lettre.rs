//! **Ce que l'œil compte comme une lettre** : un signe, et tout ce qui s'y attache.
//!
//! Une famille d'émojis (👨‍👩‍👧) est faite de cinq caractères, un drapeau (🇫🇷) de deux, un pouce de couleur
//! (👍🏽) de deux, un « é » venu d'un Mac de deux aussi. Le curseur les franchit d'un pas, l'effacement les
//! retire d'un coup, et l'écran les dessine d'un seul dessin.
//!
//! C'est la part du découpage d'Unicode (UAX #29, « grapheme clusters » ; UTS #51 pour les émojis) dont
//! Glucose a besoin. Les écritures à syllabes composées (thaï, hindi, coréen décomposé) n'y sont pas :
//! elles demandent aussi un moteur de mise en forme, que Glucose n'a pas.

/// Le joint : il tient ensemble deux émojis qui n'en font qu'un.
pub const JOINT: char = '\u{200D}';

/// Une demi-lettre de drapeau : deux font un pays.
fn est_un_demi_drapeau(c: char) -> bool {
    matches!(c, '\u{1F1E6}'..='\u{1F1FF}')
}

/// Ce signe s'attache-t-il à celui d'avant ? Un accent, un ton de peau, le choix « en émoji », le cadre
/// d'une touche, les lettres cachées d'un drapeau de région, le joint.
fn s_attache(c: char) -> bool {
    c >= '\u{300}'
        && matches!(c,
            '\u{300}'..='\u{36F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | JOINT
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FE20}'..='\u{FE2F}'
            | '\u{1F3FB}'..='\u{1F3FF}'
            | '\u{E0020}'..='\u{E007F}')
}

/// Un signe que le joint peut unir à un autre : les blocs où vivent les émojis.
fn est_un_dessin(c: char) -> bool {
    matches!(c, '©' | '®' | '\u{203C}'..='\u{3299}' | '\u{1F000}'..='\u{1FAFF}') && !s_attache(c)
}

/// **La fin de la lettre qui commence à `debut`** ; `debut` est une frontière de caractère.
pub fn fin_de_lettre(texte: &str, debut: usize) -> usize {
    let mut signes = texte[debut..].char_indices().map(|(i, c)| (debut + i, c));
    let Some((_, premier)) = signes.next() else {
        return texte.len();
    };
    let mut attend_un_drapeau = est_un_demi_drapeau(premier);
    let dessin = est_un_dessin(premier);
    let mut avant = premier;
    for (i, c) in signes {
        let suit = s_attache(c)
            || (attend_un_drapeau && est_un_demi_drapeau(c))
            || (dessin && avant == JOINT && est_un_dessin(c));
        if !suit || premier == '\n' {
            return i;
        }
        attend_un_drapeau = false;
        avant = c;
    }
    texte.len()
}

/// **Le début de la lettre qui porte l'octet `a`** : `a` lui-même, s'il est déjà entre deux lettres.
///
/// On recule jusqu'à un endroit sûr — un signe qui ne s'attache à rien d'avant lui —, puis on compte les
/// lettres depuis là : les drapeaux vont par deux, et rien d'autre ne dit lequel commence.
pub fn debut_de_lettre(texte: &str, a: usize) -> usize {
    let ici = |i: usize| texte[i..].chars().next();
    let mut sur = a;
    while let (Some(c), Some(avant)) = (ici(sur), texte[..sur].chars().next_back()) {
        let tient = s_attache(c)
            || (est_un_demi_drapeau(c) && est_un_demi_drapeau(avant))
            || (avant == JOINT && est_un_dessin(c));
        if !tient {
            break;
        }
        sur -= avant.len_utf8();
    }
    while sur < a {
        let fin = fin_de_lettre(texte, sur);
        if fin > a {
            break;
        }
        sur = fin;
    }
    sur
}

/// **Les lettres d'un texte**, chacune avec l'octet où elle commence.
pub fn lettres(texte: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut ou = 0;
    std::iter::from_fn(move || {
        let debut = ou;
        (debut < texte.len()).then(|| {
            ou = fin_de_lettre(texte, debut);
            (debut, &texte[debut..ou])
        })
    })
}

#[cfg(test)]
mod tests;
