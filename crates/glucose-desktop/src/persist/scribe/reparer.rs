//! **Réparer quand il dit oui** (fiche 334 ; demande du 11/12) : la réparation de
//! la fiche 330 ne se fait plus seule à l'ouverture. Le scribe garde les en-têtes retrouvés
//! entiers ; quand la réponse est « Oui », il range l'original entier, récrit leurs seize octets,
//! et rend ce qu'ils disaient avant et après — de quoi la défaire (`Ctrl+Z`) et la refaire.

use super::Plume;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

/// Des octets à leur place dans le fichier.
pub type EnPlace = Vec<(u64, Vec<u8>)>;

/// Ce qu'une réparation a fait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reparation {
    /// Où l'original est rangé, entier.
    pub copie: PathBuf,
    /// Les en-têtes tels qu'ils étaient, abîmés : `Ctrl+Z` les remet.
    pub avant: EnPlace,
    /// Les en-têtes réparés : `Ctrl+Y` les remet.
    pub apres: EnPlace,
}

impl Plume {
    /// **Répare ce qui attend**, sous le verrou : tout ce qui a été confié d'abord sur le disque,
    /// puis l'original rangé, puis les en-têtes. Une copie qui échoue ne répare rien.
    pub(super) fn reparer(&mut self) -> Result<Reparation, String> {
        if self.a_reparer.is_empty() {
            return Err("rien à réparer".to_string());
        }
        self.exiger_son_nom()?;
        self.synchroniser()?;
        let dire = |e: std::io::Error| format!("{} : {e}", self.chemin.display());
        let mut avant = Vec::with_capacity(self.a_reparer.len());
        for e in &self.a_reparer {
            let mut lus = vec![0; e.octets.len()];
            self.fichier.seek(SeekFrom::Start(e.place)).map_err(dire)?;
            self.fichier.read_exact(&mut lus).map_err(dire)?;
            avant.push((e.place, lus));
        }
        let copie = super::super::recuperation::refaire_les_en_tetes(
            &mut self.fichier,
            &self.chemin,
            &self.a_reparer,
            &self.saisies,
        )
        .map_err(dire)?
        .ok_or("l'original n'a pas pu être rangé : rien n'est réparé")?;
        let apres = (self.a_reparer.drain(..))
            .map(|e| (e.place, e.octets.to_vec()))
            .collect();
        Ok(Reparation {
            copie,
            avant,
            apres,
        })
    }

    /// **Remet ces octets à leur place** — défaire ou refaire une réparation —, poussés sur le
    /// disque. Seulement là où une réparation a écrit.
    pub(super) fn recrire(&mut self, octets: &EnPlace) -> Result<(), String> {
        self.exiger_son_nom()?;
        self.synchroniser()?;
        let dire = |e: std::io::Error| format!("{} : {e}", self.chemin.display());
        for (place, o) in octets {
            self.fichier.seek(SeekFrom::Start(*place)).map_err(dire)?;
            #[cfg(test)]
            super::chute::tomber_a(super::chute::Lieu::EnTete);
            self.fichier.write_all(o).map_err(dire)?;
        }
        crate::persist::pousser::son_contenu(&self.fichier).map_err(dire)
    }
}
