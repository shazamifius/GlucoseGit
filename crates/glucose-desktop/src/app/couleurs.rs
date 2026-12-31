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

    /// **Pose le thème que ses couches composent, en pleine session** (PRESET-2) : rien
    /// d'autre à faire. Chaque cache qui garde des pixels du thème l'a dans sa clé (THEME-2,
    /// fiche 221) — la bande, le rail, le fil d'Ariane, la minimap, les tiroirs, les composants :
    /// la prochaine image se refait aux nouvelles couleurs, comme au lancement (les épreuves
    /// `preset_2_les_couleurs_aussitot_*`, sur les deux voies). Aucun n'est vidé : le compte de
    /// dessins qui nomme leur texture pour la carte ne fait que monter, et un cache vidé le
    /// faisait repartir à un, un nom déjà donné à l'ancienne texture — la carte l'aurait gardée.
    /// Les tuiles du canevas ne gardent que des photos ; une photo introuvable, la seule qu'on
    /// peigne aux couleurs du thème, laisse sa tuile provisoire, jamais gardée
    /// (`renderer/scene/image.rs`).
    pub(crate) fn appliquer_le_theme(&mut self) {
        self.charger_le_theme();
        self.sonder();
    }

    /// **Le thème que ses couches composent** — Glucose, son preset (PRESET-2 : ses fautes se
    /// disent quand on le choisit), puis le sien —, et ce qui ne va pas dans le sien.
    pub(crate) fn theme_compose(&self) -> (Theme, Option<String>) {
        match self.sa_couche_de_theme() {
            Ok(couche) => {
                let (theme, fautes) = self.theme_sur(&couche);
                (theme, Faute::dire(&fautes))
            }
            Err(dit) => (self.theme_sur("").0, Some(dit)),
        }
    }

    /// **Le thème que composent Glucose, son preset et cette couche à lui**, et ses fautes.
    pub(crate) fn theme_sur(&self, couche: &str) -> (Theme, Vec<Faute>) {
        self.composer(couche, true)
    }

    /// **Le thème de ce qui sort de l'écran** : une image exportée, une copie, ce qu'une IA voit, un preset qu'on donne. Aucun essai
    /// n'y entre : « personne d'autre ne les voit » (fiche 726).
    pub(crate) fn theme_qui_sort(&self) -> Theme {
        let couche = self.sa_couche_de_theme().unwrap_or_default();
        self.composer(&couche, false).0
    }

    fn composer(&self, couche: &str, a_l_essai: bool) -> (Theme, Vec<Faute>) {
        let mut theme = Theme::dark();
        theme.poser(&self.disque.preset_choisi.theme);
        if a_l_essai && self.ui.essais.a(crate::essais::Essai::Papier) {
            theme.poser(crate::essais::PAPIER_CLAIR);
        }
        let fautes = theme.poser(couche);
        theme.texte_nu = a_l_essai && self.lancement.texte_nu;
        theme.lumiere_de_loin = a_l_essai && self.lancement.lumiere_de_loin;
        (theme, fautes)
    }

    /// **Le texte de sa couche** : vide sans fichier ; ce qui empêche de la lire, sinon.
    pub(crate) fn sa_couche_de_theme(&self) -> Result<String, String> {
        match std::fs::read_to_string(&self.disque.theme) {
            Ok(texte) => Ok(texte),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
            Err(e) => Err(format!("le fichier ne se lit pas ({e})")),
        }
    }
}

#[cfg(test)]
#[path = "couleurs_tests.rs"]
mod tests;
