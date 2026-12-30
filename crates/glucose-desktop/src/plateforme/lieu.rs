//! **Où est maintenant le fichier qu'on tient ouvert** (🐞 455) : déplacé ou renommé sur le même disque, il garde sa poignée,
//! et Linux sait dire son nouveau chemin (`/proc/self/fd`, proc_pid_fd(5)). Ailleurs, `None` : on ne devine pas.

use std::fs::File;
use std::path::PathBuf;

/// Le nom d'un fichier dont les épreuves veulent que le chemin ne se lise pas.
#[cfg(test)]
pub const MUET: &str = "muet-455.glucose";

/// Le chemin de ce fichier, s'il se lit et désigne bien lui : un fichier effacé y porte un nom qui n'existe pas.
pub fn du_fichier(fichier: &File) -> Option<PathBuf> {
    let chemin = lire(fichier)?;
    #[cfg(test)]
    if chemin.ends_with(MUET) {
        return None;
    }
    let lui = super::numero::du_fichier(fichier)?;
    (super::numero::de(&chemin)? == lui).then_some(chemin)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn lire(fichier: &File) -> Option<PathBuf> {
    use std::os::fd::AsRawFd;
    std::fs::read_link(format!("/proc/self/fd/{}", fichier.as_raw_fd())).ok()
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn lire(_: &File) -> Option<PathBuf> {
    None
}
