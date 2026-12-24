//! **Un chemin écrit par un autre ne se regarde qu'une fois su qu'il est d'ici.**
//!
//! Sous Windows, demander seulement si `\\machine\photo.png` existe présente déjà le compte de l'utilisateur à cette
//! machine. Le texte qu'on colle, l'adresse qu'on glisse viennent souvent d'une page web : leur chemin se juge donc à son
//! écriture, puis à ce que Windows sait de sa lettre, sans aller la voir.

use std::path::Path;

/// **Rien ne se regarde avant qu'on sache que c'est ici** : `regarder` n'est appelé que sur un disque de cet appareil.
pub fn si_c_est_ici(chemin: &Path, regarder: impl FnOnce(&Path) -> bool) -> bool {
    est_ici(chemin) && regarder(chemin)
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
#[cfg(any(windows, test))]
fn lettre(chemin: &Path) -> Option<&str> {
    let texte = chemin.to_str()?;
    let [l, b':', b'/' | b'\\', ..] = texte.as_bytes() else {
        return None;
    };
    l.is_ascii_alphabetic().then(|| &texte[..2])
}

#[cfg(test)]
pub(crate) mod tests;
