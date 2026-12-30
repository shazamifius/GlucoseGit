//! **Une couleur choisie, lisible comme une encre** (fiche 683) : la même nuance, éclaircie sur un fond sombre, assombrie sur un fond
//! clair, juste assez pour se lire.
//!
//! Un texte sans papier prend la couleur qu'on lui a choisie, comme les quatre couleurs d'un stylo. Mais une couleur se choisit pour ce
//! qu'elle dit, pas pour son contraste : un bleu de nuit ne se lirait pas sur le canevas.

use super::{lineaire, Oklch, Rgb, DIFFERENCE_A_PEINE_VISIBLE};

/// **Le contraste d'un texte qu'on lit longtemps** : 7 pour 1, le niveau AAA de WCAG 2.2 (critère 1.4.6).
pub const CONTRASTE_DE_LECTURE: f64 = 7.0;

/// La luminance relative d'une couleur (WCAG 2.2) : 0 pour le noir, 1 pour le blanc.
fn luminance((r, g, b): Rgb) -> f64 {
    let [r, g, b] = [r, g, b].map(|c| lineaire(f64::from(c) / 255.0));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// **Le contraste de deux couleurs** (WCAG 2.2) : de 1, la même, à 21, le noir sur le blanc.
pub fn contraste(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// **L'encre de cette teinte sur ces fonds** : elle-même si elle s'y lit déjà ([`CONTRASTE_DE_LECTURE`] sur chacun) ; sinon la même
/// nuance, à la clarté la plus proche de la sienne où elle se lit, aussi vive que l'écran le permet là.
///
/// Des fonds où rien ne se lirait si bien (un gris moyen) reçoivent le blanc ou le noir, celui qui s'y lit le mieux.
pub fn encre(teinte: Rgb, fonds: &[Rgb]) -> Rgb {
    let au_pire = |c: Rgb| {
        let contrastes = fonds.iter().map(|f| contraste(c, *f));
        contrastes.fold(f64::INFINITY, f64::min)
    };
    let se_lit = |c: Rgb| au_pire(c) >= CONTRASTE_DE_LECTURE;
    if se_lit(teinte) {
        return teinte;
    }
    let sienne = Oklch::des_octets(teinte);
    let a_la_clarte = |l: f64| {
        let c = sienne.c.min(Oklch::chroma_maximale(l, sienne.h));
        Oklch { l, c, ..sienne }.octets()
    };
    let vers_le_clair = au_pire((255, 255, 255)) >= au_pire((0, 0, 0));
    let mut lisible = if vers_le_clair { 1.0 } else { 0.0 };
    let mut illisible = sienne.l;
    // Un dixième de ce que l'œil distingue : plus fin, personne ne le verrait.
    while f64::abs(lisible - illisible) > DIFFERENCE_A_PEINE_VISIBLE / 10.0 {
        let milieu = (lisible + illisible) / 2.0;
        if se_lit(a_la_clarte(milieu)) {
            lisible = milieu;
        } else {
            illisible = milieu;
        }
    }
    a_la_clarte(lisible)
}

#[cfg(test)]
#[path = "encre_tests.rs"]
mod tests;
