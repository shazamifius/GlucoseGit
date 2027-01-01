//! **Ce qu'une lecture peut faire naître de plus que ce que ses octets portent.**

use super::Reader;
use crate::error::{CoreError, CoreResult};

/// **Ce qu'une importation peut faire naître en mémoire, en tout** (🐞 156 et 159, fiche 391) — et ce que l'histoire
/// d'un document peut recopier au-delà de ce que son fichier porte (🐞 302, fiche 545).
/// DEFLATE dilate jusqu'à mille fois, et le RLE des colonnes sans limite : sans borne, quelques
/// mégaoctets forgés demandaient des gigaoctets, et l'application tombait faute de mémoire.
/// 512 Mio, c'est des dizaines de millions d'opérations, au-delà des dix millions de nœuds de la
/// charte qu'aucun document de Glucose Tauri n'a approchés ; et une machine de 4 Go y survit.
/// Ce qu'une lecture décompresse et chaque opération qu'elle annonce s'y comptent, **avant**
/// d'être réservés : beaucoup de petites bombes ne font pas une grande.
pub const DILATATION_MAX: usize = 512 << 20;

/// **Ce qu'une suite de lectures peut encore prendre** : ce qu'elle recopie au-delà de ce que ses octets portent, et la place de
/// ce qu'elle fait naître.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reste {
    recopie: Option<usize>,
    /// **La place que les nœuds lus peuvent encore occuper** (🐞 540) : trente octets d'un fichier en font cinq cents en mémoire.
    place: Option<usize>,
    /// Celle qu'un document lu du début peut prendre.
    accordee: usize,
    /// Ce que les cases lues ajouteront au document, une fois leur geste appliqué ; négatif s'il l'allège.
    garde: i64,
}

impl Reste {
    pub fn entier() -> Self {
        Self::dans(usize::MAX)
    }

    /// Un document qui ne doit pas occuper plus que `place`.
    pub fn dans(place: usize) -> Self {
        Self {
            recopie: Some(DILATATION_MAX),
            place: Some(place),
            accordee: place,
            garde: 0,
        }
    }

    /// Le droit de recopier, entier de nouveau.
    pub(crate) fn recopie_rendue(self) -> Self {
        Self {
            recopie: Some(DILATATION_MAX),
            ..self
        }
    }

    /// Ce qu'une lecture à part a recopié compte ; la place qu'elle a prise, non.
    pub(crate) fn recopie_de(self, autre: Self) -> Self {
        Self {
            recopie: autre.recopie,
            ..self
        }
    }

    /// Un document relu du début remplace celui d'avant : toute la place est à lui.
    pub(crate) fn place_rendue(self) -> Self {
        Self {
            place: Some(self.accordee),
            ..self
        }
    }

    /// Le même compte de recopie, sans borne de place : le document est ouvert.
    pub(crate) fn sans_borne(self) -> Self {
        Self {
            recopie: self.recopie,
            ..Self::entier()
        }
    }

    /// **Un geste s'est lu et s'applique** : des places qu'il a prises depuis `avant`, le document ne garde que celle de ce qui
    /// change. Le reste se rend, sinon mille gestes sur un même texte compteraient mille textes.
    pub(crate) fn geste_applique(self, avant: Self) -> Self {
        let place = self.place.and(avant.place).and_then(|p| {
            if self.garde < 0 {
                let rendue = usize::try_from(self.garde.unsigned_abs()).unwrap_or(usize::MAX);
                return Some(p.saturating_add(rendue).min(self.accordee));
            }
            p.checked_sub(usize::try_from(self.garde).ok()?)
        });
        Self {
            place,
            garde: 0,
            ..self
        }
    }

    /// Une lecture a demandé plus : rien de ce qui suit ne se lit, et ce n'est pas un fichier abîmé.
    pub fn depasse(self) -> bool {
        self.recopie.is_none() || self.place.is_none()
    }

    /// Ce document n'entre pas dans la place qu'on lui accorde.
    pub(crate) fn a_l_etroit(self) -> bool {
        self.place.is_none()
    }

    /// Pourquoi, une fois dépassé.
    pub(crate) fn refus(self) -> CoreError {
        match self.place {
            None => pas_la_place(),
            Some(_) => trop_grand(),
        }
    }

    #[cfg(test)]
    pub fn de(octets: usize) -> Self {
        Self {
            recopie: Some(octets),
            ..Self::entier()
        }
    }

    /// Ce qui s'y est payé.
    #[cfg(test)]
    pub fn paye(self) -> usize {
        DILATATION_MAX - self.recopie.expect("pas dépassé")
    }

    /// Ce que les nœuds lus occupent.
    #[cfg(test)]
    pub fn occupe(self) -> usize {
        self.accordee - self.place.expect("il tient")
    }
}

fn pas_la_place() -> CoreError {
    CoreError::DeserializationError(
        "il prendrait plus de mémoire que cet appareil n'en a de libre. Le fichier est intact. Ferme d'autres applications et \
         rouvre-le, ou ouvre-le sur un appareil qui a plus de mémoire."
            .to_string(),
    )
}

fn trop_grand() -> CoreError {
    CoreError::DeserializationError(
        "ce document se déploie en plus de mémoire que Glucose n'en prend pour l'ouvrir — il n'a pas été touché"
            .to_string(),
    )
}

impl<'a> Reader<'a> {
    /// Une lecture qui poursuit d'autres : `reste` est ce qu'elles ont laissé.
    pub(crate) fn avec(data: &'a [u8], reste: Reste) -> Self {
        Self {
            reste,
            ..Self::new(data)
        }
    }

    /// Ce qui reste à cette lecture, pour la suivante.
    pub(crate) fn reste(&self) -> Reste {
        self.reste
    }

    /// Reprend le compte là où une lecture faite à part l'a laissé.
    pub(crate) fn reprendre(&mut self, reste: Reste) {
        self.reste = reste;
    }

    /// **Une case vient de se lire** : son avant a pris la place de `debut` à `milieu`, son après celle qui suit.
    pub(crate) fn une_case(&mut self, debut: Reste, milieu: Reste) {
        let prise = |a: Reste, b: Reste| match (a.place, b.place) {
            (Some(a), Some(b)) => i64::try_from(a - b).unwrap_or(i64::MAX),
            _ => 0,
        };
        let (avant, apres) = (prise(debut, milieu), prise(milieu, self.reste));
        self.reste.garde = self.reste.garde.saturating_add(apres - avant);
    }

    /// **Paie `n` octets que l'entrée ne porte pas**, avant de les réserver (🐞 302).
    pub(crate) fn payer(&mut self, n: usize) -> CoreResult<()> {
        self.reste.recopie = self.reste.recopie.and_then(|r| r.checked_sub(n));
        self.reste.recopie.map(drop).ok_or_else(trop_grand)
    }

    /// **Prend la place de `n` octets en mémoire**, avant de la réserver (🐞 540).
    pub(crate) fn occuper(&mut self, n: usize) -> CoreResult<()> {
        self.reste.place = self.reste.place.and_then(|r| r.checked_sub(n));
        self.reste.place.map(drop).ok_or_else(pas_la_place)
    }

    /// Refuse tout de suite ce qui coûtera au moins `n`, sans le payer.
    pub(crate) fn pouvoir_payer(&mut self, n: usize) -> CoreResult<()> {
        let avant = self.reste;
        self.payer(n)?;
        self.reste = avant;
        Ok(())
    }
}
