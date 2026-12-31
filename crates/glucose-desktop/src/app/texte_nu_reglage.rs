//! **« Texte nu »** (fiche 670) : au repos, les textes se posent sans leur papier ni leur lueur (fiche 682). Éteint d'origine, retenu
//! d'un lancement à l'autre ; rien ne change dans le document.

use super::minicarte_reglage::retenir;
use crate::app::GlucoseApp;
use std::path::Path;

/// Le fichier du réglage : « oui » quand il est allumé.
const FICHIER: &str = "texte-nu";

/// Le choix retenu ; ce qui ne se lit pas vaut éteint.
pub(crate) fn retenu(reglages: &Path) -> bool {
    dit_oui(reglages, FICHIER)
}

/// Ce réglage est-il retenu allumé ? Sans dossier de réglages, rien ne l'est.
pub(super) fn dit_oui(reglages: &Path, fichier: &str) -> bool {
    let lu = match reglages.as_os_str().is_empty() {
        true => None,
        false => std::fs::read_to_string(reglages.join(fichier)).ok(),
    };
    lu.is_some_and(|t| t.trim() == "oui")
}

impl GlucoseApp {
    /// Pose ce choix sur le thème d'aujourd'hui ; ceux qui suivront le liront ([`GlucoseApp::theme_sur`]).
    pub(super) fn poser_le_texte_nu(&mut self, nu: bool) {
        self.lancement.texte_nu = nu;
        self.renderer.theme.texte_nu = nu;
    }

    /// L'autre choix, tout de suite, et retenu.
    pub(crate) fn basculer_le_texte_nu(&mut self) {
        let nu = !self.lancement.texte_nu;
        self.poser_le_texte_nu(nu);
        let mot = if nu { "oui" } else { "non" };
        // Rien à annoncer : ses textes changent sous ses yeux.
        if let Err(e) = retenir(&self.lancement.reglages, FICHIER, mot) {
            (self.ui).show_alerte(format!("Ce choix ne sera pas retenu : {e}"));
        }
        self.sonder();
    }
}

#[cfg(test)]
#[path = "texte_nu_reglage_tests.rs"]
mod tests;
