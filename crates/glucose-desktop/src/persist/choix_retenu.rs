//! **Un réglage qui ne dit que oui ou non** : retenu dans le dossier des réglages, un fichier chacun.

use std::path::Path;

/// **Un choix retenu** : un fichier vide dans ce dossier. Sa présence veut dire oui.
pub(crate) fn choisi(reglages: &Path, nom: &str) -> bool {
    !reglages.as_os_str().is_empty() && reglages.join(nom).exists()
}

/// Retient ce choix, ou l'oublie. Un dossier de réglages vide n'écrit nulle part (🐞 281).
pub(crate) fn retenir_le_choix(reglages: &Path, nom: &str, oui: bool) -> std::io::Result<()> {
    if reglages.as_os_str().is_empty() {
        return Err(std::io::Error::other("aucun dossier de réglages"));
    }
    let chemin = reglages.join(nom);
    if oui {
        std::fs::create_dir_all(reglages)?;
        return std::fs::write(chemin, b"");
    }
    match std::fs::remove_file(chemin) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
