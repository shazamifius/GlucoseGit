//! **La trace d'un document** (🐞 270, fiche 530) : de quoi le reconnaître sous n'importe quel nom, et savoir jusqu'où il va.
//!
//! Un nom de fichier n'est pas une identité : il se reprend, se remplace depuis l'explorateur, se restaure d'une vieille
//! copie. L'histoire du fichier, elle, ne se refait pas : l'instant où il est né, et son `n`-ième geste — quand, et de quelle
//! main. **Un fichier qui porte cette trace est le même document, et contient au moins jusque-là** : une copie plus vieille
//! n'a pas encore ce geste, un autre document en a un autre. Alléger un fichier garde les deux (`histoire/recrire.rs`).
//!
//! Rien ne change dans le format : tout était déjà écrit.

use super::{Ecriture, Ouvert};

/// L'instant de naissance, combien de gestes, et le dernier d'entre eux.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trace {
    naissance: i64,
    gestes: usize,
    instant: i64,
    auteur: u64,
}

impl Trace {
    /// Celle d'un document qui naît.
    pub(super) fn neuve(naissance: i64) -> Self {
        Self {
            naissance,
            gestes: 0,
            instant: 0,
            auteur: 0,
        }
    }

    /// Celle de ce fichier, tel qu'on l'a lu.
    pub(super) fn de(ouvert: &Ouvert) -> Self {
        let neuve = Self::neuve(ouvert.manifeste.saved_at);
        Self::au_geste(ouvert, ouvert.gestes.len()).unwrap_or(neuve)
    }

    /// Celle de ce document après son `gestes`-ième geste, tel que ce fichier le dit.
    pub(crate) fn au_geste(ouvert: &Ouvert, gestes: usize) -> Option<Self> {
        let g = ouvert.gestes.get(gestes.checked_sub(1)?)?;
        Some(Self::neuve(ouvert.manifeste.saved_at).apres(gestes, g.instant, g.auteur))
    }

    /// Combien de gestes le document portait.
    pub(crate) fn gestes(&self) -> usize {
        self.gestes
    }

    /// L'instant où le document est né.
    pub(super) fn naissance(&self) -> i64 {
        self.naissance
    }

    /// La même, un geste écrit : il est le `gestes`-ième.
    pub(super) fn apres(self, gestes: usize, instant: i64, auteur: u64) -> Self {
        Self {
            gestes,
            instant,
            auteur,
            ..self
        }
    }

    /// **Ce fichier est-il ce document, au moins aussi avancé ?**
    ///
    /// Ce geste abîmé depuis (un octet du disque) ne dit plus ni quand ni qui, mais il tient encore sa place : le
    /// fichier va bien jusque-là, et sa naissance le reconnaît.
    pub fn est_dans(&self, ouvert: &Ouvert) -> bool {
        let abime = |rang| ouvert.abimees.iter().any(|a| a.geste == Some(rang));
        let geste = match self.gestes.checked_sub(1) {
            None => true,
            Some(rang) => (ouvert.gestes.get(rang)).is_some_and(|g| {
                (g.instant, g.auteur) == (self.instant, self.auteur) || abime(rang)
            }),
        };
        geste && ouvert.manifeste.saved_at == self.naissance
    }

    /// Sur une ligne, pour le souvenir.
    pub fn ecrire(&self) -> String {
        let Self {
            naissance,
            gestes,
            instant,
            auteur,
        } = self;
        format!("{naissance}/{gestes}/{instant}/{auteur}")
    }

    /// Relue ; rien si la ligne est abîmée.
    pub fn lire(ligne: &str) -> Option<Self> {
        let mut mots = ligne.split('/');
        let lue = Self {
            naissance: mots.next()?.parse().ok()?,
            gestes: mots.next()?.parse().ok()?,
            instant: mots.next()?.parse().ok()?,
            auteur: mots.next()?.parse().ok()?,
        };
        mots.next().is_none().then_some(lue)
    }
}

impl Ecriture {
    /// La trace du document, tout ce qu'on a confié au scribe compris : sûre une fois synchronisé.
    pub fn trace(&self) -> Trace {
        self.tenue.trace
    }

    /// Le même document, sans dire jusqu'où il va : vrai dès que son fichier existe.
    pub fn naissance(&self) -> Trace {
        Trace::neuve(self.tenue.trace.naissance)
    }
}
