//! **Un chemin écrit par un autre ne se regarde qu'une fois su qu'il est d'ici.**
//!
//! Sous Windows, demander seulement si `\\machine\photo.png` existe présente déjà le compte de l'utilisateur à cette
//! machine. Le texte qu'on colle, l'adresse qu'on glisse viennent souvent d'une page web : leur chemin se juge donc à son
//! écriture, puis à ce que Windows sait de sa lettre, sans aller la voir.

use std::path::{Path, PathBuf};

/// **Rien ne se regarde avant qu'on sache que c'est ici** : `regarder` n'est appelé que sur un disque de cet appareil.
pub fn si_c_est_ici(chemin: &Path, regarder: impl FnOnce(&Path) -> bool) -> bool {
    est_ici(chemin) && regarder(chemin)
}

/// **Où mène un chemin**, lu sur son écriture seule.
#[derive(Debug, PartialEq, Eq)]
pub enum Cote {
    /// Une lettre, un dossier : ce qui est derrière, l'utilisateur l'a branché lui-même.
    Branche,
    /// La machine que le chemin nomme.
    Machine(String),
    /// Aucun endroit que Glucose sache lire.
    Inconnu,
}

/// **Un chemin écrit par une autre application** — un fichier copié, un fichier glissé. Il ne se regarde pas : son chemin
/// ne sort d'ici que par une porte qui dit pourquoi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheminDAutrui(PathBuf);

impl From<PathBuf> for CheminDAutrui {
    fn from(chemin: PathBuf) -> Self {
        Self(chemin)
    }
}

impl CheminDAutrui {
    pub fn cote(&self) -> Cote {
        let ecrit = self.0.to_string_lossy();
        // Ailleurs que sous Windows, un partage est un dossier que l'utilisateur a monté.
        if !cfg!(windows) && ecrit.starts_with('/') {
            return Cote::Branche;
        }
        cote_de_windows(&ecrit)
    }

    /// **Y a-t-il là de quoi coller ?** Ce qui est branché se regarde ; une machine nommée, non : la question viendra.
    pub fn se_propose(&self) -> bool {
        match self.cote() {
            Cote::Branche => self.0.exists(),
            Cote::Machine(_) => true,
            Cote::Inconnu => false,
        }
    }

    /// Le chemin, s'il est de ce qui est branché ici.
    pub fn branche(self) -> Option<PathBuf> {
        (self.cote() == Cote::Branche).then_some(self.0)
    }

    /// **Le chemin, parce que l'utilisateur l'a voulu** : il l'a glissé lui-même, ou il a répondu oui.
    pub fn voulu(self) -> PathBuf {
        self.0
    }
}

/// `C:\…` et `\\?\C:\…` sont une lettre ; `\\nas\…` et `\\?\UNC\nas\…` nomment « nas ». Les fichiers de Linux dans
/// Windows (`\\wsl.localhost\…`) ne quittent pas l'appareil.
fn cote_de_windows(ecrit: &str) -> Cote {
    let ecrit = ecrit.replace('/', "\\");
    let sans_prefixe = ecrit.strip_prefix(r"\\?\").map(|long| {
        let partage = long.strip_prefix(r"UNC\");
        partage.map_or_else(|| long.to_string(), |p| format!(r"\\{p}"))
    });
    let court = sans_prefixe.unwrap_or(ecrit);
    if lettre(Path::new(&court)).is_some() {
        return Cote::Branche;
    }
    let machine = (court.strip_prefix(r"\\")).and_then(|r| r.split('\\').next());
    match machine.unwrap_or_default() {
        "" | "." | "?" => Cote::Inconnu,
        m if m.eq_ignore_ascii_case("wsl.localhost") => Cote::Branche,
        m => Cote::Machine(m.to_string()),
    }
}

/// **Ni un fichier ni un dossier** : un tube, une prise, un périphérique. L'ouvrir attendrait quelqu'un, le lire ne
/// finirait pas.
pub fn est_sans_fin(chemin: &Path) -> bool {
    std::fs::metadata(chemin).is_ok_and(|m| !m.is_file() && !m.is_dir())
}

/// **Lit un fichier ordinaire, jusqu'à `plafond` octets** (🐞 322). Un tube, un périphérique (`/dev/zero`) ne finissent jamais ; un
/// fichier trop gros se refuse avant de remplir la mémoire. Le refus dit pourquoi.
pub fn lire_borne(chemin: &Path, plafond: usize) -> Result<Vec<u8>, String> {
    use std::io::Read;
    // Avant d'ouvrir : ouvrir un tube attend déjà quelqu'un.
    let dit = std::fs::metadata(chemin).map_err(|e| e.to_string())?;
    if !dit.is_file() {
        return Err("ce n'est pas un fichier".into());
    }
    let mut octets = Vec::new();
    let lu = std::fs::File::open(chemin)
        .and_then(|f| f.take(plafond as u64 + 1).read_to_end(&mut octets));
    lu.map_err(|e| e.to_string())?;
    match octets.len() > plafond {
        true => Err(format!("il pèse plus de {} Mo", plafond >> 20)),
        false => Ok(octets),
    }
}

/// Ailleurs que sous Windows, un partage est monté d'abord, par l'utilisateur : aucun chemin ne mène de lui-même à une autre
/// machine. Celui qui s'écrit comme pour y aller (`\\machine\…`, `//machine/…`) n'est pas d'ici non plus.
#[cfg(not(windows))]
pub fn est_ici(chemin: &Path) -> bool {
    let barre = |o: &u8| matches!(o, b'/' | b'\\');
    let octets = chemin.as_os_str().as_encoded_bytes();
    !octets
        .first_chunk::<2>()
        .is_some_and(|o| o.iter().all(barre))
}

/// **Cette lettre est-elle un disque de cet appareil ?** Un lecteur réseau, ou une lettre qui en remplace une autre, se
/// nomme autrement dans la table de Windows.
#[cfg(windows)]
pub fn est_ici(chemin: &Path) -> bool {
    use windows::{core::HSTRING, Win32::Storage::FileSystem::QueryDosDeviceW};
    let Some(lecteur) = lettre(chemin) else {
        return false;
    };
    let mut cible = [0u16; 512];
    // SAFETY: le nom et le tampon vivent pendant l'appel, qui connaît la taille du tampon.
    let ecrit = unsafe { QueryDosDeviceW(&HSTRING::from(lecteur), Some(&mut cible)) };
    ecrit > 0 && String::from_utf16_lossy(&cible).starts_with(r"\Device\HarddiskVolume")
}

/// **La lettre de lecteur qui ouvre ce chemin** (`C:`), suivie de sa racine. Toute autre écriture peut mener à une autre
/// machine : `\\machine\…`, `//machine/…`, `\\?\UNC\…`, `\\.\…`.
fn lettre(chemin: &Path) -> Option<&str> {
    let texte = chemin.to_str()?;
    let [l, b':', b'/' | b'\\', ..] = texte.as_bytes() else {
        return None;
    };
    l.is_ascii_alphabetic().then(|| &texte[..2])
}

#[cfg(test)]
pub(crate) mod tests;
