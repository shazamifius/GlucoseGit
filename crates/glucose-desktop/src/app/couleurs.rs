//! **Son thème** (THEME-1, fiche 218) : la couche de couleurs de l'utilisateur, `theme.txt` dans
//! le dossier de l'application, posée sur celle de Glucose au lancement — comme ses raccourcis
//! (fiche 74). Glucose ne l'écrit jamais : c'est son texte.

use super::GlucoseApp;
use crate::theme::{Faute, Theme, FICHIER};

impl GlucoseApp {
    /// **Lit son thème** et le pose sur celui de Glucose et de son preset. Un fichier absent est
    /// une couche vide ; une ligne fausse ne change rien et se dit, avec son numéro — les autres
    /// s'appliquent.
    pub(crate) fn charger_le_theme(&mut self) {
        let (theme, dit) = self.theme_compose();
        self.renderer.theme = theme;
        if let Some(dit) = dit {
            self.ui
                .ajouter_au_toast(format!("Ton thème ({FICHIER}) : {dit}"));
        }
    }

    /// **Le thème que ses couches composent** — Glucose, son preset (PRESET-2 : ses fautes se
    /// disent quand on le choisit), puis le sien —, et ce qui ne va pas dans le sien.
    pub(crate) fn theme_compose(&self) -> (Theme, Option<String>) {
        let mut theme = Theme::dark();
        theme.poser(&self.disque.preset_choisi.theme);
        let dit = match std::fs::read_to_string(&self.disque.theme) {
            Ok(texte) => Faute::dire(&theme.poser(&texte)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => Some(format!("le fichier ne se lit pas ({e})")),
        };
        (theme, dit)
    }
}

#[cfg(test)]
#[path = "couleurs_tests.rs"]
mod tests;
