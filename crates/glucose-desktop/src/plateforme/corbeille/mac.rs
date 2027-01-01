//! **La Corbeille du Mac** : `trashItemAtURL` y met le fichier, le renomme s'il le faut, et rend son nouveau chemin.

use super::Jete;
use objc2_foundation::{NSFileManager, NSString, NSURL};
use std::path::{Path, PathBuf};

pub(super) fn jeter(fichier: &Path) -> Result<Jete, String> {
    let chemin = fichier.to_str().ok_or("ce nom ne se lit pas")?;
    let de = NSURL::fileURLWithPath(&NSString::from_str(chemin));
    let mut ou = None;
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&de, Some(&mut ou))
        .map_err(|e| e.localizedDescription().to_string())?;
    let ou = ou
        .and_then(|u| u.path())
        .map(|p| PathBuf::from(p.to_string()));
    Ok(Jete {
        dou: fichier.to_path_buf(),
        ou: ou.ok_or("la Corbeille ne dit pas où elle l'a mis")?,
        fiche: None,
    })
}
