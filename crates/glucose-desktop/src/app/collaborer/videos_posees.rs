//! **Les vidéos que CET appareil a posées à côté** (fiche 239) — et seulement elles.
//!
//! Une vidéo gardée à côté ne voyage que par son affiche : son fichier reste sur le disque de celui
//! qui l'a posée. Pour qu'un autre appareil la fasse venir entière, celui-là la sert **par
//! morceaux, à celui qui la demande**. Mais le chemin d'une vidéo est écrit dans le document, que
//! chacun peut écrire : le servir sur la foi du document, ce serait servir `~/.ssh/…` à qui l'y
//! écrit. **Le registre est donc à part** : un fichier de ce poste, où ne s'inscrit qu'une vidéo
//! que la main d'ici a posée. Ce qui n'y est pas ne se sert jamais.
//!
//! **Pas de mémoire entre deux demandes** : le demandeur dit d'où il en est (`depuis`), on lui rend
//! le morceau suivant. La mémoire ne tient qu'un morceau, et une coupure du réseau se reprend où
//! elle s'est arrêtée.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// **La taille d'un morceau de vidéo** : sous la limite d'une lettre (64 Mo en 64 morceaux de 1 Mo
/// scellés, fiche 117) avec de la marge, et assez petite pour que la mémoire n'en tienne qu'un.
pub const MORCEAU_VIDEO: u64 = 8 * 1024 * 1024;

/// Le nom du fichier du registre, dans le dossier d'état de ce poste.
pub const FICHIER: &str = "videos-posees.txt";

/// **Inscrit cette vidéo** : la main d'ici l'a posée à côté. Un chemin qui tiendrait sur deux
/// lignes ne s'inscrit pas — le registre est une ligne par chemin.
pub fn retenir(registre: &Path, video: &str) -> std::io::Result<()> {
    if video.is_empty() || video.contains(['\n', '\r']) || est_posee(registre, video) {
        return Ok(());
    }
    if let Some(dossier) = registre.parent() {
        std::fs::create_dir_all(dossier)?;
    }
    let mut texte = std::fs::read_to_string(registre).unwrap_or_default();
    if !texte.is_empty() && !texte.ends_with('\n') {
        texte.push('\n');
    }
    texte.push_str(video);
    texte.push('\n');
    crate::persist::atomic::ecrire_d_un_bloc(registre, texte.as_bytes())
}

/// Cette vidéo est-elle inscrite ? Le chemin doit être exactement celui qu'on a inscrit.
pub fn est_posee(registre: &Path, video: &str) -> bool {
    std::fs::read_to_string(registre).is_ok_and(|t| t.lines().any(|l| l == video))
}

/// **Le morceau suivant d'une vidéo posée ici**, à partir de l'octet `depuis` : ses octets et la
/// taille du fichier. À sa fin ou au-delà, un morceau **vide** avec la taille : se taire laissait
/// le demandeur bloqué pour toujours sur un partiel entier jamais renommé, ou plus long que le
/// fichier d'ici. Rien si elle n'est pas inscrite ou si le fichier a disparu.
pub fn tranche(registre: &Path, video: &str, depuis: u64) -> Option<(Vec<u8>, u64)> {
    if !est_posee(registre, video) {
        return None;
    }
    let mut fichier = std::fs::File::open(video).ok()?;
    let total = fichier.metadata().ok()?.len();
    if depuis >= total {
        return Some((Vec::new(), total));
    }
    fichier.seek(SeekFrom::Start(depuis)).ok()?;
    let mut octets = Vec::new();
    fichier.take(MORCEAU_VIDEO).read_to_end(&mut octets).ok()?;
    Some((octets, total))
}

/// **L'empreinte du fichier entier d'une vidéo posée ici**, pour que le demandeur vérifie ce qu'il
/// reçoit. Calculée une fois par état du fichier (chemin, taille, date) : sans cette mémoire, chaque
/// morceau de 8 Mo relirait la vidéo entière.
pub fn empreinte(registre: &Path, video: &str) -> Option<[u8; 32]> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock, PoisonError};
    type Etat = (String, u64, Option<std::time::SystemTime>);
    static MEMOIRE: OnceLock<Mutex<HashMap<Etat, [u8; 32]>>> = OnceLock::new();
    if !est_posee(registre, video) {
        return None;
    }
    let meta = std::fs::metadata(video).ok()?;
    let etat = (video.to_string(), meta.len(), meta.modified().ok());
    let memoire = MEMOIRE.get_or_init(Mutex::default);
    if let Some(e) = memoire
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&etat)
    {
        return Some(*e);
    }
    let e = super::videos_venues::empreinte_du_fichier(Path::new(video))?;
    memoire
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(etat, e);
    Some(e)
}

#[cfg(test)]
mod tests;
