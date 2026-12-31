//! **« Couleur de l'interface… »** (THEME-2, fiche 221) : la palette, dont les rangées sont les
//! couleurs de l'interface dites en français (`assets/themes/noms.txt`), chacune avec son nom
//! dans `theme.txt` et sa couleur d'aujourd'hui ; Entrée ouvre la roue sur celle en évidence —
//! le modèle de Blender (*Preferences ‣ Themes* : chaque couleur nommée, un sélecteur).

use super::{rang_de, Etat};
use crate::app::GlucoseApp;
use crate::commandes::dire::selon_la_main;
use crate::ui::question::{Precision, Reponse};

/// Ce que la palette dit tant qu'on n'a rien écrit.
pub(super) const AIDE: &str = selon_la_main(
    "Écris ce qu'elle peint (« fond », « bord », « texte »…) ; Entrée ouvre la roue sur elle.",
    "Écris ce qu'elle peint (« fond », « bord », « texte »…), puis touche-la : la roue s'ouvre.",
);

/// **Les couleurs que ce filtre trouve**, les meilleures d'abord, puis dans l'ordre de la table :
/// leur nom dans `theme.txt`, et ce qu'elles peignent.
pub(crate) fn trouvees(filtre: &str) -> Vec<(&'static str, &'static str)> {
    let mut v: Vec<_> = crate::theme::les_couleurs_dites()
        .into_iter()
        .enumerate()
        .filter_map(|(rang, (nom, dit))| Some((rang_de(filtre, dit, nom)?, rang, nom, dit)))
        .collect();
    v.sort_by_key(|(qualite, rang, ..)| (*qualite, *rang));
    v.into_iter().map(|(.., nom, dit)| (nom, dit)).collect()
}

impl GlucoseApp {
    /// **La rangée de cette couleur** : ce qu'elle peint, avec une majuscule ; dessous, son nom
    /// dans `theme.txt` et sa couleur d'aujourd'hui.
    pub(super) fn rangee_de_couleur(&self, (nom, dit): (&str, &str)) -> (String, Precision) {
        let mut lettres = dit.chars();
        let libelle = lettres
            .next()
            .map(|p| p.to_uppercase().chain(lettres).collect())
            .unwrap_or_default();
        let couleur = self.renderer.theme.couleur_nommee(nom);
        let texte = match couleur {
            Some(c) => format!("{nom}   {}", crate::theme::hexadecimal(c)),
            None => nom.to_string(),
        };
        let precision = Precision {
            texte,
            introuvable: false,
            eclats: Vec::new(),
            rails: Vec::new(),
            groupe: None,
            dessous: false,
            tuile: None,
        };
        (libelle, precision)
    }

    /// **Entrée** : la roue s'ouvre sur la couleur de ce rang.
    pub(super) fn colorer_depuis_la_palette(&mut self, etat: &Etat, reponse: Reponse) {
        if let Reponse::Choix(i) = reponse {
            if let Some(&(nom, _)) = trouvees(&etat.filtre).get(i) {
                self.ouvrir_la_roue_sur_l_interface(nom);
            }
        }
    }
}
