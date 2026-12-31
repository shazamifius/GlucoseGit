//! **« Lumière de loin »** (fiche 675) : quand on ne lit plus, les textes nus s'éclairent de la couleur de qui les a écrits. Éteinte
//! d'origine, retenue d'un lancement à l'autre ; rien ne change dans le document.

use super::minicarte_reglage::retenir;
use super::texte_nu_reglage::dit_oui;
use crate::app::GlucoseApp;
use std::path::Path;

/// Le fichier du réglage : « oui » quand il est allumé.
const FICHIER: &str = "lumiere-de-loin";

/// Le choix retenu ; ce qui ne se lit pas vaut éteint.
pub(crate) fn retenue(reglages: &Path) -> bool {
    dit_oui(reglages, FICHIER)
}

impl GlucoseApp {
    /// Pose ce choix sur le thème d'aujourd'hui ; ceux qui suivront le liront ([`GlucoseApp::theme_sur`]).
    pub(super) fn poser_la_lumiere(&mut self, allumee: bool) {
        self.lancement.lumiere_de_loin = allumee;
        self.renderer.theme.lumiere_de_loin = allumee;
    }

    /// **Sa rangée dans « Essais… » n'est là que où elle peut paraître** : la carte graphique dessine.
    pub(super) fn sait_eclairer(&self) -> bool {
        let au_processeur = (self.presenter.as_ref()).is_some_and(|p| p.carte().is_none());
        !self.lancement.sans_carte && !au_processeur
    }

    /// Allumée, et des textes nus à éclairer.
    pub(super) fn eclaire_de_loin(&self) -> bool {
        self.lancement.lumiere_de_loin && self.lancement.texte_nu
    }

    /// **Un papier la couvrirait : l'allumer met les textes à nu.** L'éteindre les laisse comme ils sont.
    pub(super) fn basculer_la_lumiere_de_loin(&mut self) {
        let vers = !self.eclaire_de_loin();
        if vers && !self.lancement.texte_nu {
            self.basculer_le_texte_nu();
        }
        if vers != self.lancement.lumiere_de_loin {
            self.basculer_la_lumiere();
        }
    }

    /// L'autre choix, tout de suite, et retenu.
    fn basculer_la_lumiere(&mut self) {
        let allumee = !self.lancement.lumiere_de_loin;
        self.poser_la_lumiere(allumee);
        let mot = if allumee { "oui" } else { "non" };
        if let Err(e) = retenir(&self.lancement.reglages, FICHIER, mot) {
            self.ui
                .show_alerte(format!("Ce choix ne sera pas retenu : {e}"));
        }
        self.sonder();
    }
}

#[cfg(test)]
#[path = "lumiere_reglage_tests.rs"]
mod tests;
