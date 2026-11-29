//! **Son thème** (THEME-1, fiche 218) : la couche de couleurs de l'utilisateur, `theme.txt` dans
//! le dossier de l'application, posée sur celle de Glucose au lancement — comme ses raccourcis
//! (fiche 74). Glucose ne l'écrit jamais : c'est son texte.

use super::GlucoseApp;
use crate::theme::{Theme, FICHIER};

impl GlucoseApp {
    /// **Lit son thème** et le pose sur celui de Glucose. Un fichier absent est une couche vide ;
    /// une ligne fausse ne change rien et se dit, avec son numéro — les autres s'appliquent.
    pub(crate) fn charger_le_theme(&mut self) {
        let mut theme = Theme::dark();
        let dit = match std::fs::read_to_string(&self.disque.theme) {
            Ok(texte) => {
                let fautes = theme.poser(&texte);
                fautes.first().map(|f| {
                    let autres = fautes.len() - 1;
                    let et = if autres > 0 {
                        format!(" (et {autres} autre(s))")
                    } else {
                        String::new()
                    };
                    format!("ligne {} : {}{et}", f.ligne, f.raison)
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => Some(format!("le fichier ne se lit pas ({e})")),
        };
        self.renderer.theme = theme;
        if let Some(dit) = dit {
            self.ui
                .ajouter_au_toast(format!("Ton thème ({FICHIER}) : {dit}"));
        }
    }
}

#[cfg(test)]
#[path = "couleurs_tests.rs"]
mod tests;
