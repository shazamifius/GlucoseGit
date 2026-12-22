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
}

#[cfg(test)]
mod tests;
