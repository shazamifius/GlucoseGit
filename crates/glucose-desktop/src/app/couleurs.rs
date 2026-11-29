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

    /// **Pose le thème que ses couches composent, en pleine session** (PRESET-2) : les caches
    /// de la chrome gardent leurs pixels par contenu, pas par couleur — la bande, le rail, le
    /// fil d'Ariane, la minimap, les tiroirs, les textures de la carte graphique. Ils sont
    /// oubliés : la prochaine image se refait aux nouvelles couleurs, comme au lancement (les
    /// épreuves `preset_2_les_couleurs_aussitot_*`, sur les deux voies). Les tuiles du canevas,
    /// non : elles ne gardent que des photos ; une photo introuvable, la seule qu'on peigne aux
    /// couleurs du thème, laisse sa tuile provisoire, jamais gardée (`renderer/scene/image.rs`).
    pub(crate) fn appliquer_le_theme(&mut self) {
        self.charger_le_theme();
        self.ui.bande_cache = None;
        self.ui.rail_cache = None;
        self.ui.ariane_cache = None;
        self.ui.minimap_cache = None;
        self.dock_cache = Default::default();
        if let Some(presenter) = self.presenter.as_mut() {
            // Tout ce que la carte tient se refait depuis le magasin (MEMOIRE-2) : c'est le geste.
            presenter.rendre_la_memoire(true);
        }
        self.mark_dirty();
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
