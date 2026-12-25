//! **Le nom des photos, à côté de leur clé** (fiche 329) : la clé part chez les autres, le nom reste ici.

use super::{Objets, PREFIXE_D_UN_FICHIER};
use glucose_core::types::NomsDesPhotos;
use std::path::Path;
use std::sync::Arc;

impl Objets {
    /// **Le nom des photos**, tel que ce document le garde ici (fiche 329) : le seul endroit où il se demande.
    pub fn noms(&self) -> Arc<NomsDesPhotos> {
        self.noms
            .read()
            .map_or_else(|_| Arc::default(), |n| Arc::clone(&n))
    }

    /// Cette clé s'appelle ainsi.
    pub fn nommer(&self, cle: &str, nom: &str) {
        if let Ok(mut n) = self.noms.write() {
            Arc::make_mut(&mut n).retenir(cle, nom);
        }
    }

    /// Ceux d'un document qu'on ouvre.
    pub fn reprendre_les_noms(&self, noms: NomsDesPhotos) {
        if let Ok(mut n) = self.noms.write() {
            *n = Arc::new(noms);
        }
    }

    pub(super) fn nommer_d_apres(&self, cle: &str, chemin: &Path) {
        if let Some(nom) = chemin.file_name().and_then(|n| n.to_str()) {
            self.nommer(cle, nom);
        }
    }
}

/// Ce que la clé dit à la place du nom : « image.jpg ». L'extension, seulement si c'est celle d'une image ou d'une vidéo :
/// « plan.paul » dirait encore Paul.
pub(super) fn sans_nom(chemin: &Path) -> String {
    const IMAGES: [&str; 10] = [
        "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif", "tiff", "heic",
    ];
    let extension = chemin
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase);
    let connue = |e: &String| {
        let e = e.as_str();
        IMAGES.contains(&e) || crate::renderer::video::signature::EXTENSIONS.contains(&e)
    };
    extension
        .filter(connue)
        .map_or_else(|| "image".into(), |e| format!("image.{e}"))
}

/// **Le nom du fichier d'où vient cette clé** : celui d'un fichier posé, ou d'un chemin d'avant. Une image collée ou
/// détourée n'en a pas.
pub fn nom_du_fichier<'a>(noms: &'a NomsDesPhotos, cle: &'a str) -> Option<&'a str> {
    let nomme = cle.starts_with(PREFIXE_D_UN_FICHIER) || Path::new(cle).is_absolute();
    nomme.then(|| noms.de_la_cle(cle)).flatten()
}
