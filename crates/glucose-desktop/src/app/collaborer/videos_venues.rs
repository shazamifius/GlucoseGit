//! **Les vidéos qu'on fait venir d'un autre appareil** (fiche 239), côté demandeur.
//!
//! On demande le morceau qui suit ce qu'on a (`depuis`) ; chaque morceau reçu s'ajoute au fichier
//! partiel, puis on demande le suivant, jusqu'au bout. **Aucune mémoire côté serveur** : une
//! coupure du réseau se reprend où l'on en était (le fichier partiel dit où), et la mémoire ne tient
//! qu'un morceau. Un morceau qui ne tombe pas à l'octet attendu — une répétition, un trou — se jette.

use std::io::Write;
use std::path::{Path, PathBuf};

/// **Une vidéo en chemin.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Venue {
    /// Où s'écrit ce qui est arrivé ; renommé quand tout est là.
    pub partiel: PathBuf,
    /// Où elle sera une fois entière.
    pub entier: PathBuf,
    /// Ce qui est arrivé, en octets.
    pub recu: u64,
    /// Sa taille, dite par l'autre appareil au premier morceau (0 tant qu'on ne l'a pas lue).
    pub total: u64,
    /// L'empreinte du fichier entier, dite par l'autre appareil : vérifiée quand tout est arrivé.
    pub attendue: Option<[u8; 32]>,
}

/// **L'empreinte SHA-256 d'un fichier**, lue par tranches de 1 Mo : jamais entier en mémoire.
pub(crate) fn empreinte_du_fichier(chemin: &Path) -> Option<[u8; 32]> {
    use std::io::Read;
    let mut f = std::fs::File::open(chemin).ok()?;
    let mut flux = glucose_core::hash::Sha256Flux::new();
    let mut bloc = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut bloc).ok()?;
        if n == 0 {
            return Some(flux.finir());
        }
        flux.donner(&bloc[..n]);
    }
}

/// Un nom de fichier stable pour une clé (un chemin d'un autre appareil) : FNV-1a, qui ne change
/// jamais d'une exécution à l'autre — la reprise en dépend.
pub(crate) fn nom_de(cle: &str) -> String {
    let h = cle.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{h:016x}.video")
}

/// **Les copies reçues devenues inutiles s'effacent à la réouverture** (🐞 35) : la clé que le
/// document lu porte n'a plus besoin de sa copie à côté. Jamais pendant la séance : le décodeur
/// et le lecteur ouvrent la copie à leur heure, et l'effacer sous eux rendait la vidéo
/// introuvable jusqu'à la relance. Le nom vient de la clé : seul un fichier de ce dossier part.
pub(crate) fn effacer_la_copie_scellee(dossier: &Path, cle: &str) {
    let _ = std::fs::remove_file(dossier.join(nom_de(cle)));
}

/// **Ce qu'un morceau a fait.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suite {
    /// Il n'était pas celui qu'on attendait : rien n'a changé.
    Jete,
    /// Il est écrit ; il en reste, en pour cent.
    Encore(u8),
    /// Tout est là : le fichier entier est à sa place.
    Entiere,
    /// Tout est arrivé, mais l'empreinte n'est pas celle que l'autre appareil annonce : ce n'est
    /// pas la même vidéo (un reste d'un autre fichier de même chemin). Le partiel est effacé ; rien
    /// n'entre au document.
    Abimee,
}

impl Venue {
    /// **On commence, ou on reprend** : ce qui est déjà dans le partiel compte.
    pub fn commencer(dossier: &Path, nom: &str) -> Self {
        let entier = dossier.join(nom);
        let partiel = dossier.join(format!("{nom}.partiel"));
        let recu = std::fs::metadata(&partiel).map_or(0, |m| m.len());
        Self {
            partiel,
            entier,
            recu,
            total: 0,
            attendue: None,
        }
    }

    /// **Un morceau arrive**, de l'octet `debut` : il s'ajoute s'il tombe où l'on en est.
    pub fn recevoir(&mut self, debut: u64, total: u64, octets: &[u8]) -> std::io::Result<Suite> {
        // Le partiel d'un autre fichier (même chemin, autre contenu) : plus grand que la vidéo
        // annoncée, il ne peut pas en être le début. On repart de zéro plutôt que de recoller.
        if total > 0 && self.recu > total {
            let _ = std::fs::remove_file(&self.partiel);
            self.recu = 0;
            return Ok(Suite::Encore(0));
        }
        // Un morceau vide ne vaut que pour dire « tu as tout » : le partiel entier prend sa place.
        let rien = octets.is_empty() && (total == 0 || debut != total);
        if debut != self.recu || rien || total < debut + octets.len() as u64 {
            return Ok(Suite::Jete);
        }
        if let Some(dossier) = self.partiel.parent() {
            std::fs::create_dir_all(dossier)?;
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.partiel)?;
        f.write_all(octets)?;
        f.sync_all()?;
        self.recu += octets.len() as u64;
        self.total = total;
        if self.recu < total {
            return Ok(Suite::Encore((self.recu * 100 / total) as u8));
        }
        // Ce qui est arrivé est-il bien ce qu'on annonçait ? Jamais un fichier recollé de travers.
        if let Some(attendue) = self.attendue {
            if empreinte_du_fichier(&self.partiel) != Some(attendue) {
                let _ = std::fs::remove_file(&self.partiel);
                self.recu = 0;
                return Ok(Suite::Abimee);
            }
        }
        // Une vidéo déjà venue, et redemandée : la nouvelle prend sa place.
        let _ = std::fs::remove_file(&self.entier);
        crate::persist::atomic::renommer_sans_ecraser(&self.partiel, &self.entier)?;
        Ok(Suite::Entiere)
    }
}

#[cfg(test)]
mod tests;
