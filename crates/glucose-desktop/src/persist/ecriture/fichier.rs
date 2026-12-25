//! **À quoi un document se reconnaît d'un jour à l'autre** (ACCES-3, fiche 559) : le fichier où l'on écrit, par
//! le numéro que lui donne le système, et l'instant où le document est né, que son histoire garde.
//!
//! Le numéro suit un fichier renommé ou déplacé, et distingue une copie. L'instant distingue un autre document
//! versé dans le même fichier (`cp autre.glucose le-mien.glucose` garde le numéro). Aucun des deux seul ne
//! suffit ; la [`super::trace`] ne distingue pas une copie, et change à chaque geste.

use super::{Ecriture, Scribe};
use crate::plateforme::numero;
use std::path::{Path, PathBuf};

/// Le fichier où l'on écrivait la dernière fois qu'on a regardé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Tenu {
    chemin: PathBuf,
    numero: Option<String>,
}

impl Tenu {
    pub(super) fn de(scribe: &Scribe, chemin: &Path) -> Self {
        Self {
            chemin: chemin.to_path_buf(),
            numero: scribe.numero(),
        }
    }
}

impl Ecriture {
    /// **Ce document, dans ce fichier.** Aucun si le système ne donne pas de numéro.
    pub fn document_tenu(&self) -> Option<String> {
        Some(self.nommer(&self.scribe.numero()?))
    }

    fn nommer(&self, numero: &str) -> String {
        format!("{numero}/{}", self.trace.naissance())
    }

    /// **Glucose a-t-il changé de fichier sous ce document ?** Rend comment il se reconnaissait, et comment il
    /// se reconnaît : on l'a allégé, nommé, renommé, et l'ancien fichier n'est plus à sa place. L'ancien y est
    /// encore : c'est une copie (« Enregistrer sous »), et rien ne la suit.
    pub fn son_fichier_a_change(&mut self) -> Option<(String, String)> {
        let neuf = Tenu::de(&self.scribe, &self.chemin);
        if self.tenu.as_ref() == Some(&neuf) {
            return None;
        }
        let apres = neuf.numero.clone();
        let ancien = self.tenu.replace(neuf)?;
        let (avant, apres) = (ancien.numero?, apres?);
        if avant == apres || numero::de(&ancien.chemin).as_ref() == Some(&avant) {
            return None;
        }
        Some((self.nommer(&avant), self.nommer(&apres)))
    }
}
