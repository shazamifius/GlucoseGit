//! **Les vidéos que CET appareil a posées à côté** (fiche 239) — et seulement elles.
//!
//! Une vidéo gardée à côté ne voyage que par son affiche : son fichier reste sur le disque de celui
//! qui l'a posée. Pour qu'un autre appareil la fasse venir entière, celui-là la sert **par
//! morceaux, à celui qui la demande**. Mais le chemin d'une vidéo est écrit dans le document, que
//! chacun peut écrire : le servir sur la foi du document, ce serait servir `~/.ssh/…` à qui l'y
//! écrit. **Le registre est donc à part** : un fichier de ce poste, où ne s'inscrit qu'une vidéo
//! que la main d'ici a posée, avec le document où elle l'a posée ([`Registre`]). Ce qui n'y est pas
//! ne se sert jamais.
//!
//! **Pas de mémoire entre deux demandes** : le demandeur dit d'où il en est (`depuis`), on lui rend
//! le morceau suivant. La mémoire ne tient qu'un morceau, et une coupure du réseau se reprend où
//! elle s'est arrêtée.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// **La taille d'un morceau de vidéo** : sous la limite d'une lettre (64 Mo en 64 morceaux de 1 Mo
/// scellés, fiche 117) avec de la marge, et assez petite pour que la mémoire n'en tienne qu'un.
pub const MORCEAU_VIDEO: u64 = 8 * 1024 * 1024;

/// Le nom du fichier du registre, dans le dossier d'état de ce poste.
pub const FICHIER: &str = crate::chemins::VIDEOS_POSEES;

/// **Une liste de ce poste, vue d'un document** : ce que la main d'ici a posé dans celui-là, et dans
/// lui seul. Un autre document qui nommerait le même fichier n'y trouve rien.
#[derive(Debug, Clone)]
pub struct Registre {
    pub fichier: PathBuf,
    pub document: String,
}

impl Registre {
    fn ligne(&self, quoi: &str) -> String {
        format!("{}\t{quoi}", self.document)
    }

    pub fn retenir(&self, quoi: &str) -> std::io::Result<()> {
        match quoi.is_empty() {
            true => Ok(()),
            false => retenir(&self.fichier, &self.ligne(quoi)),
        }
    }

    pub fn est_posee(&self, quoi: &str) -> bool {
        est_posee(&self.fichier, &self.ligne(quoi))
    }

    /// **Le dernier retenu qui commence ainsi**, sans ce début : pour une carte qui change de fichier, le plus récent.
    pub fn dernier(&self, debut: &str) -> Option<String> {
        let lu = std::fs::read_to_string(&self.fichier).ok()?;
        let debut = self.ligne(debut);
        (lu.lines().rev())
            .find_map(|l| l.strip_prefix(&debut))
            .map(str::to_string)
    }

    /// **Retient, même s'il l'était déjà** : il redevient le dernier.
    pub fn retenir_en_dernier(&self, quoi: &str) -> std::io::Result<()> {
        inscrire(&self.fichier, &self.ligne(quoi))
    }

    /// Ce que ce document a de retenu, chaque chose une fois, à sa dernière place.
    fn retenus(&self) -> Vec<String> {
        let lu = std::fs::read_to_string(&self.fichier).unwrap_or_default();
        let ici = self.ligne("");
        let mut vus = std::collections::HashSet::new();
        let mut v: Vec<String> = (lu.lines().rev())
            .filter_map(|l| l.strip_prefix(&ici))
            .filter(|quoi| vus.insert(*quoi))
            .map(str::to_string)
            .collect();
        v.reverse();
        v
    }

    /// **Le document a pris un autre nom** : ce qui y était posé l'y suit, dans le même ordre.
    pub fn suivre(&self, vers: &str) -> std::io::Result<()> {
        let vers = Self {
            fichier: self.fichier.clone(),
            document: vers.into(),
        };
        let siens = self.retenus();
        if vers.retenus().ends_with(&siens) {
            return Ok(());
        }
        (siens.iter()).try_for_each(|quoi| vers.retenir_en_dernier(quoi))
    }
}

/// **Inscrit cette ligne** : la main d'ici l'a posé ce qu'elle dit. Un chemin qui tiendrait sur deux
/// lignes ne s'inscrit pas — le registre est une ligne par chemin.
///
/// **Une seule écriture, en fin de fichier** (🐞 55) : lire le registre, y ajouter, puis le
/// réécrire perdait la ligne de qui écrivait en même temps (deux fenêtres, et toutes les épreuves,
/// qui partagent un même registre hors lancement) : la seconde écrasait la première. Ajouter d'un
/// coup ne se marche pas dessus. Une ligne qu'une coupure aurait laissée à moitié se referme avant.
fn retenir(registre: &Path, video: &str) -> std::io::Result<()> {
    match video.is_empty() || est_posee(registre, video) {
        true => Ok(()),
        false => inscrire(registre, video),
    }
}

/// La ligne, à la fin du registre, qu'elle y soit déjà ou non.
fn inscrire(registre: &Path, video: &str) -> std::io::Result<()> {
    use std::io::Write;
    if video.contains(['\n', '\r']) {
        return Ok(());
    }
    if let Some(dossier) = registre.parent() {
        std::fs::create_dir_all(dossier)?;
    }
    let mut fichier = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .append(true)
        .open(registre)?;
    let longueur = fichier.metadata()?.len();
    let mut dernier = *b"\n";
    if longueur > 0 {
        fichier.seek(SeekFrom::Start(longueur - 1))?;
        fichier.read_exact(&mut dernier)?;
    }
    let ouverture = if dernier == *b"\n" { "" } else { "\n" };
    fichier.write_all(format!("{ouverture}{video}\n").as_bytes())
}

/// Cette ligne est-elle inscrite ? Exactement celle-là.
fn est_posee(registre: &Path, video: &str) -> bool {
    std::fs::read_to_string(registre).is_ok_and(|t| t.lines().any(|l| l == video))
}

/// **Le morceau suivant d'une vidéo posée ici**, à partir de l'octet `depuis` : ses octets et la
/// taille du fichier. À sa fin ou au-delà, un morceau **vide** avec la taille : se taire laissait
/// le demandeur bloqué pour toujours sur un partiel entier jamais renommé, ou plus long que le
/// fichier d'ici. Rien si elle n'est pas inscrite ou si le fichier a disparu.
pub fn tranche(registre: &Registre, video: &str, depuis: u64) -> Option<(Vec<u8>, u64)> {
    if !registre.est_posee(video) {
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
pub fn empreinte(registre: &Registre, video: &str) -> Option<[u8; 32]> {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock, PoisonError};
    type Etat = (String, u64, Option<std::time::SystemTime>);
    static MEMOIRE: OnceLock<Mutex<HashMap<Etat, [u8; 32]>>> = OnceLock::new();
    if !registre.est_posee(video) {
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
