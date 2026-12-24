//! **Un fichier qui se lit devient une carte** : son contenu en Markdown, son chemin gardé.

use crate::app::GlucoseApp;
use crate::interactions::miroir_disque::atelier::markdown_du_fichier;
use glucose_core::types::Annotation;
use std::path::Path;

impl GlucoseApp {
    /// **La carte d'un fichier lisible** ; ce qu'il a à dire de lui attend le compte-rendu du lot (🐞 221). `None` s'il ne se
    /// lit pas.
    pub(crate) fn carte_lisible(
        &mut self,
        path: &Path,
        name: &str,
        ou: (f64, f64),
    ) -> Option<Annotation> {
        let (markdown, remarques) = markdown_du_fichier(path, name)?;
        self.depot.remarques.extend(remarques);
        Some(self.carte_de_markdown(path, markdown, ou))
    }

    /// **Un fichier reçu que Glucose ne lit pas ne devient pas une tuile** : au téléphone, elle mènerait dans le dossier privé
    /// de Glucose, que personne ne peut ouvrir. Sa copie se retire, et le compte-rendu dit son nom avant tout le reste.
    /// Rend `false` si ce fichier n'est pas une copie reçue.
    pub(super) fn refuser_une_copie_recue(&mut self, path: &Path, name: &str) -> bool {
        if !self.est_recue(path) {
            return false;
        }
        crate::interactions::video::retirer(path);
        let refus = format!("« {name} » n'est ni un texte, ni une image, ni une vidéo");
        self.depot.remarques.insert(0, refus);
        true
    }
}

#[cfg(test)]
mod tests;
