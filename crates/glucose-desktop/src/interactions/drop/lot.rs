//! Un lot à poser : ce qu'un dépôt apporte, rangé par nature.

use crate::plateforme::disque_d_ici::est_sans_fin;
use crate::plateforme::moisson::{self, Recu};
use std::path::PathBuf;

/// **Un lot à poser** : des fichiers, ce qu'une page a livré, des adresses — les raccourcis
/// Internet déjà rangés parmi les adresses.
pub(crate) struct Lot {
    pub(super) fichiers: Vec<PathBuf>,
    pub(super) recus: Vec<Recu>,
    pub(super) liens: Vec<String>,
    /// Ce que le lot porte n'est qu'une copie, celle de ce rapatriement : elle se pose à la taille de son original.
    pub(super) apercu: Option<u64>,
    /// L'adresse d'où viennent ses images, qu'elles gardent.
    pub(super) origine: Option<String>,
    /// Ce que le système a annoncé et qui n'a pas pu être lu : rien à poser, mais un raté à
    /// dire (PARTAGE-1).
    pub(super) illisibles: usize,
    /// Ce que ce lot a à dire de lui-même, après le compte de ce qui est posé.
    pub(super) remarque: Option<String>,
    /// Un texte partagé, sous ce qui l'accompagne (PARTAGE-3).
    pub(super) texte: Option<String>,
    /// Le nom de la membrane où ses images se rangent, si elles forment un tout.
    pub(super) ensemble: Option<String>,
}

impl Lot {
    /// **Un raccourci Internet est une adresse**, d'où qu'il vienne (DEPOT-WEB-2) : il rejoint
    /// les liens, et se pose en carte qu'on peut suivre plutôt qu'en carte qui porte son nom de
    /// fichier.
    pub(crate) fn de(paths: &[PathBuf], recus: Vec<Recu>, liens: &[String]) -> Self {
        // Un tube, un périphérique ne finissent jamais de se lire : comptés parmi les illisibles, jamais
        // ouverts. Un chemin qui n'existe plus suit son cours, et se dit plus loin.
        let (paths, sans_fin): (Vec<PathBuf>, Vec<PathBuf>) =
            (paths.iter().cloned()).partition(|c| !est_sans_fin(c));
        let (fichiers, adresses) = moisson::lire_les_raccourcis(&paths);
        let (recus, adresses_recues) = moisson::separer_les_raccourcis(recus);
        let liens = liens
            .iter()
            .cloned()
            .chain(adresses)
            .chain(adresses_recues)
            .collect();
        Self {
            fichiers,
            recus,
            liens,
            apercu: None,
            origine: None,
            illisibles: sans_fin.len(),
            remarque: None,
            texte: None,
            ensemble: None,
        }
    }

    /// Ce lot n'est qu'une copie, que l'original remplacera.
    pub(crate) fn en_apercu(self, apercu: Option<u64>) -> Self {
        Self { apercu, ..self }
    }

    /// Ces images viennent de cette adresse.
    pub(crate) fn venu_de(self, origine: Option<String>) -> Self {
        Self { origine, ..self }
    }

    /// Ce lot compte aussi ce qui n'a pas pu être lu.
    pub(crate) fn avec_des_illisibles(self, illisibles: usize) -> Self {
        let illisibles = self.illisibles + illisibles;
        Self { illisibles, ..self }
    }

    /// Ce lot dit aussi cela.
    pub(crate) fn avec_une_remarque(self, remarque: Option<String>) -> Self {
        Self { remarque, ..self }
    }

    /// Ce lot porte aussi ce texte.
    pub(crate) fn avec_un_texte(self, texte: Option<String>) -> Self {
        Self { texte, ..self }
    }

    /// Ses images forment un tout, qui porte ce nom.
    pub(crate) fn en_ensemble(self, ensemble: Option<String>) -> Self {
        Self { ensemble, ..self }
    }

    pub(super) fn attendus(&self) -> usize {
        let textes = usize::from(self.texte.is_some());
        self.fichiers.len() + self.recus.len() + self.liens.len() + textes + self.illisibles
    }
}

// Un tube nommé se fabrique sous Unix.
#[cfg(all(test, unix))]
mod tests;
