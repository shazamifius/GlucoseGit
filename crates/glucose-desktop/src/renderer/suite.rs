//! **Un texte coupé le dit** (536, fiche 706) : sous une case de storyboard, dans un sous-titre, la place
//! est comptée. La dernière ligne montrée laisse la sienne au compte des lignes qu'on ne lit pas en
//! entier — « ↓ 3 LIGNES », les mots des cartes ([`crate::renderer::card::signe`]).

use super::card::signe::{self, Cote};
use super::wrap::wrap_paragraph;
use crate::typography::{Face, TextStyle, Typography};

/// Ce qu'on montre d'un texte : ses lignes, et le compte de ce qui manque à droite de la dernière.
pub(super) struct Montre<'a> {
    pub lignes: Vec<&'a str>,
    pub compte: Option<Compte>,
}

/// Le compte : ses mots, leur style, leur largeur.
pub(super) struct Compte {
    pub mots: String,
    pub style: TextStyle,
    pub largeur: f32,
}

/// **`lignes` dans `places` lignes** de `largeur`, écrites dans ce `style` : telles quelles si elles
/// tiennent.
pub(super) fn tenir<'a>(
    typographie: &Typography,
    mut lignes: Vec<&'a str>,
    (largeur, places): (f32, usize),
    style: TextStyle,
) -> Montre<'a> {
    let toutes = lignes.len();
    if toutes <= places || places == 0 {
        lignes.truncate(places);
        return Montre {
            lignes,
            compte: None,
        };
    }
    let petit = TextStyle {
        size: style.size * signe::CORPS,
        face: Face::Mono,
        ..style
    };
    let mesure = |mots: &str| typographie.measure_text(mots, petit.size, petit.face).0;
    lignes.truncate(places);
    let derniere = lignes[places - 1];
    // La place du plus long compte possible : elle ne dépend pas de ce qu'il dira.
    let reste = largeur - mesure(&signe::texte(Cote::Bas, toutes)) - style.size / 2.0;
    let avance = |_: usize, c: char| typographie.advance(c, style.size, style.face);
    let gardee = match reste > 0.0 {
        true => wrap_paragraph(derniere, reste, avance)[0],
        false => (0, 0),
    };
    lignes[places - 1] = &derniere[gardee.0..gardee.1];
    let entamee = lignes[places - 1].trim_end() != derniere.trim_end();
    let mut mots = signe::texte(Cote::Bas, toutes - places + usize::from(entamee));
    // Trop étroit pour les mots : la flèche seule.
    if mesure(&mots) > largeur {
        mots = "↓".to_string();
    }
    let largeur = mesure(&mots);
    Montre {
        lignes,
        compte: Some(Compte {
            mots,
            style: petit,
            largeur,
        }),
    }
}

#[cfg(test)]
#[path = "suite_tests.rs"]
mod tests;
