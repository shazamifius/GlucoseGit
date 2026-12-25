//! **Montrer un fichier dans l'explorateur du système**, sélectionné, jamais lancé.

use crate::app::GlucoseApp;
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
use std::path::Path;

impl GlucoseApp {
    pub(crate) fn montrer_dans_l_explorateur(&mut self, path: &str) {
        if !reveal(path) {
            self.ui
                .show_toast("Impossible d'ouvrir l'explorateur".to_string());
        }
    }
}

/// Montre un fichier dans l'explorateur du système, sélectionné mais **pas lancé**.
///
/// `explorer /select,"…"` sélectionne l'entrée dans son dossier ; la syntaxe sans espace
/// après la virgule est celle qu'attend l'Explorateur, et elle n'est pas négociable. Son
/// code de retour ne dit rien d'utile — il vaut 1 même quand la fenêtre s'ouvre —, donc on
/// ne juge que le démarrage du processus.
#[cfg(target_os = "windows")]
fn reveal(path: &str) -> bool {
    use std::os::windows::process::CommandExt;
    /// `CREATE_NO_WINDOW` : pas de console noire qui clignote derrière la fenêtre.
    const SANS_CONSOLE: u32 = 0x0800_0000;
    std::process::Command::new("explorer")
        .raw_arg(format!("/select,\"{path}\""))
        .creation_flags(SANS_CONSOLE)
        .spawn()
        .is_ok()
}

/// Montre un fichier dans le Finder, sélectionné mais **pas lancé**.
#[cfg(target_os = "macos")]
fn reveal(path: &str) -> bool {
    std::process::Command::new("open")
        .args(["-R", path])
        .spawn()
        .is_ok()
}

/// Ouvre le dossier qui contient le fichier — aucun gestionnaire de fichiers n'est commun à
/// tous les bureaux Linux, mais tous savent ouvrir un dossier.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn reveal(path: &str) -> bool {
    // Un dossier, rien d'autre : `xdg-open` lancerait le fichier qu'on lui donnerait.
    let Some(parent) = Path::new(path).parent().filter(|p| p.is_dir()) else {
        return false;
    };
    std::process::Command::new("xdg-open")
        .arg(parent)
        .spawn()
        .is_ok()
}
