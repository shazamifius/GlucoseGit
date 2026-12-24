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

/// **Ce qu'une suite de lectures peut encore recopier**, au-delà de ce que ses octets portent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reste(Option<usize>);

impl Reste {
    pub fn entier() -> Self {
        Self(Some(DILATATION_MAX))
    }

    /// Une lecture a demandé plus : rien de ce qui suit ne se lit, et ce n'est pas un fichier abîmé.
    pub fn depasse(self) -> bool {
        self.0.is_none()
    }

    #[cfg(test)]
    pub fn de(octets: usize) -> Self {
        Self(Some(octets))
    }

    /// Ce qui s'y est payé.
    #[cfg(test)]
    pub fn paye(self) -> usize {
        DILATATION_MAX - self.0.expect("pas dépassé")
    }
}

pub(crate) fn trop_grand() -> CoreError {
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

    /// **Paie `n` octets que l'entrée ne porte pas**, avant de les réserver (🐞 302).
    pub(crate) fn payer(&mut self, n: usize) -> CoreResult<()> {
        self.reste = Reste(self.reste.0.and_then(|r| r.checked_sub(n)));
        self.reste.0.map(drop).ok_or_else(trop_grand)
    }

    /// Refuse tout de suite ce qui coûtera au moins `n`, sans le payer.
    pub(crate) fn pouvoir_payer(&mut self, n: usize) -> CoreResult<()> {
        let avant = self.reste;
        self.payer(n)?;
        self.reste = avant;
        Ok(())
    }
}
