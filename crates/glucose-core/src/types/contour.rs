//! **CONTOUR-1 — le bord d'un texte, et sa lueur** (fiches 707 § 7 et 709) : comment on parle, comme une bulle de bande dessinée.
//! Rond, on dit ; carré, c'est un fait ; pointillé, on glisse une idée ; nu, rien autour des mots.
//!
//! # Deux champs de la réserve, pas un
//!
//! `contour` et `halo` vivent dans la réserve du nœud ([`super::Reserve`]) : aucun octet pour les textes qui n'en ont pas, et un
//! Glucose qui ne les connaît pas les garde. Séparés, le contour choisi par Alice et le halo éteint par Bob se gardent tous les deux.
//! Leur garde est 0 : ils ne parlent ni des mots ni de la place, et une copie les emporte.
//!
//! **Absent veut dire que personne n'a choisi** : rond avec son halo, ou nu si « Texte nu » est allumé ; aucun document d'avant ne
//! change. **`rond` écrit veut dire qu'une main l'a voulu** : il l'emporte sur le réglage, comme les trois autres. **Un mot inconnu se
//! dessine rond, et se garde** : un nuage dessiné par un Glucose d'après n'est pas perdu.

use super::reserve::Connu;
use super::{Annotation, Inconnu, Reserve};

const CONTOUR: Connu = Connu::CONTOUR;
const HALO: Connu = Connu::HALO;
/// Ce que `halo` dit quand il est éteint.
const ETEINT: &[u8] = b"0";

/// **Le contour d'un texte.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Contour {
    #[default]
    Rond,
    Carre,
    Pointille,
    Nu,
}

impl Contour {
    pub const TOUS: [Self; 4] = [Self::Rond, Self::Carre, Self::Pointille, Self::Nu];

    /// Son mot, dans le fichier et dans le nom de sa commande.
    pub fn mot(self) -> &'static str {
        match self {
            Self::Rond => "rond",
            Self::Carre => "carre",
            Self::Pointille => "pointille",
            Self::Nu => "nu",
        }
    }
}

/// **Ce qui entoure un texte** : son contour, et s'il a son halo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tour {
    pub contour: Contour,
    pub halo: bool,
    /// Une main a choisi ce contour : aucun réglage ne le défait.
    pub choisi: bool,
}

impl Default for Tour {
    fn default() -> Self {
        Self {
            contour: Contour::Rond,
            halo: true,
            choisi: false,
        }
    }
}

impl Reserve {
    fn valeur(&self, champ: Connu) -> Option<&[u8]> {
        let champ = self.champs().iter().find(|c| c.nom == champ.nom())?;
        Some(&champ.valeur)
    }

    /// La même, où ce champ vaut `valeur` et ne tient à rien ; ou sans lui.
    #[must_use]
    fn avec(&self, champ: Connu, valeur: Option<&[u8]>) -> Self {
        let nom = champ.nom();
        let autres = self.champs().iter().filter(|c| c.nom != nom).cloned();
        let neuf = valeur.map(|v| Inconnu {
            nom: nom.to_string(),
            garde: Inconnu::SEUL,
            valeur: v.to_vec(),
        });
        Self::de(autres.chain(neuf).collect())
    }
}

impl Annotation {
    /// **Ce qui l'entoure.** Seul un texte a un contour à choisir : un post-it, une membrane ont leur propre forme.
    pub fn tour(&self) -> Tour {
        if !self.a_un_contour() || self.reserve().est_vide() {
            return Tour::default();
        }
        Tour {
            contour: self.contour_choisi().unwrap_or_default(),
            halo: self.reserve().valeur(HALO) != Some(ETEINT),
            choisi: self.reserve().valeur(CONTOUR).is_some(),
        }
    }

    pub fn a_un_contour(&self) -> bool {
        matches!(self, Self::Text { .. })
    }

    /// Le contour qu'une main lui a choisi ; `None` si personne, ou si c'est un mot que cette version ne connaît pas.
    pub fn contour_choisi(&self) -> Option<Contour> {
        let mot = self.reserve().valeur(CONTOUR)?;
        (Contour::TOUS.into_iter()).find(|c| c.mot().as_bytes() == mot)
    }

    /// Lui donne ce contour ; `None` le rend au réglage, et n'écrit plus rien.
    pub fn poser_le_contour(&mut self, contour: Option<Contour>) {
        let mot = contour.map(|c| c.mot().as_bytes());
        *self.reserve_mut() = self.reserve().avec(CONTOUR, mot);
    }

    /// Allume ou éteint son halo.
    pub fn poser_le_halo(&mut self, allume: bool) {
        *self.reserve_mut() = self.reserve().avec(HALO, (!allume).then_some(ETEINT));
    }
}

#[cfg(test)]
#[path = "contour_tests.rs"]
mod tests;
