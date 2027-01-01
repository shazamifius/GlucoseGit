//! **La corbeille du système** (fiche 732) : un document jeté y va, entier, et s'en reprend. Chaque système a la sienne ; au
//! téléphone, qui n'en offre pas aux applications, un dossier « Jetés » à côté des documents.
//!
//! # Jamais effacer à la place
//!
//! Un disque peut ne pas avoir de corbeille : un partage réseau, une clé en lecture seule. L'explorateur de Windows y efface pour
//! de bon, en le demandant. Ici, on refuse, et on dit pourquoi : « jeter » promet qu'on peut reprendre.
//!
//! # Reprendre n'écrase jamais
//!
//! Sa place a pu être prise depuis. Il revient alors sous « … 2 », et c'est le geste même qui refuse un nom pris
//! ([`crate::persist::atomic::renommer_sans_ecraser`]).

use std::path::{Path, PathBuf};

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
mod bureau;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

#[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
use bureau as systeme;
#[cfg(target_os = "macos")]
use mac as systeme;
#[cfg(windows)]
use windows as systeme;

/// Le dossier des documents jetés, au téléphone.
const JETES: &str = "Jetés";

/// **Un fichier jeté** : où il était, où il est.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jete {
    pub dou: PathBuf,
    pub ou: PathBuf,
    /// Ce que la corbeille a écrit à son sujet, et qui part avec lui.
    fiche: Option<PathBuf>,
}

/// **Jette ce fichier** dans la corbeille du système, ou dit pourquoi il est resté.
#[cfg(not(target_os = "android"))]
pub fn jeter(fichier: &Path) -> Result<Jete, String> {
    let entier = std::path::absolute(fichier).map_err(|e| e.to_string())?;
    systeme::jeter(&entier)
}

/// Android n'a pas de corbeille pour une application : la nôtre.
#[cfg(target_os = "android")]
pub fn jeter(fichier: &Path) -> Result<Jete, String> {
    ranger_parmi_les_jetes(fichier)
}

/// **Le range parmi les « Jetés »**, à côté des documents : là où l'on ne voit pas les fichiers, il n'y a pas d'autre corbeille.
pub fn ranger_parmi_les_jetes(fichier: &Path) -> Result<Jete, String> {
    let dossier = fichier.with_file_name(JETES);
    std::fs::create_dir_all(&dossier).map_err(|e| e.to_string())?;
    let nom = Path::new(fichier.file_name().unwrap_or_default());
    let ou = deplacer(fichier, noms(&dossier.join(nom)))?;
    Ok(Jete {
        dou: fichier.to_path_buf(),
        ou,
        fiche: None,
    })
}

/// **Ce qui est parmi les « Jetés »** de ce dossier de documents, le dernier jeté d'abord.
pub fn les_jetes(documents: &Path) -> Vec<Jete> {
    let dans = crate::persist::documents::les_documents(&documents.join(JETES));
    let jete = |ou: PathBuf| Jete {
        dou: documents.join(ou.file_name().unwrap_or_default()),
        ou,
        fiche: None,
    };
    dans.into_iter().map(jete).collect()
}

impl Jete {
    /// **Le reprend à sa place**, ou à côté si elle est prise ; rend où il est revenu.
    pub fn reprendre(&self) -> Result<PathBuf, String> {
        if let Some(dossier) = self.dou.parent() {
            std::fs::create_dir_all(dossier).map_err(|e| e.to_string())?;
        }
        // Parmi nos « Jetés », c'est un fichier comme un autre : la Corbeille n'en tient aucune fiche.
        #[cfg(windows)]
        let revenu = match self.ou.parent().is_some_and(|d| d.ends_with(JETES)) {
            true => deplacer(&self.ou, noms(&self.dou))?,
            false => systeme::reprendre(&self.ou, noms(&self.dou))?,
        };
        #[cfg(not(windows))]
        let revenu = deplacer(&self.ou, noms(&self.dou))?;
        if let Some(fiche) = &self.fiche {
            // Une fiche qui reste ne montre qu'une ligne vide dans la corbeille : le document, lui, est revenu.
            let _ = std::fs::remove_file(fiche);
        }
        Ok(revenu)
    }
}

/// Son nom, puis « … 2 », « … 3 »…
fn noms(place: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let place = place.to_path_buf();
    let souche = place.file_stem().unwrap_or_default().to_os_string();
    let extension = place.extension().map(std::ffi::OsStr::to_os_string);
    (1u32..1_000).map(move |n| {
        if n == 1 {
            return place.clone();
        }
        let mut nom = souche.clone();
        nom.push(format!(" {n}"));
        if let Some(e) = &extension {
            nom.push(".");
            nom.push(e);
        }
        place.with_file_name(nom)
    })
}

/// Le déplace sous le premier de ces noms que rien ne porte.
fn deplacer(de: &Path, vers: impl Iterator<Item = PathBuf>) -> Result<PathBuf, String> {
    for place in vers {
        match crate::persist::atomic::renommer_sans_ecraser(de, &place) {
            Ok(()) => return Ok(place),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("aucun nom libre".into())
}

#[cfg(test)]
pub(crate) mod tests;
