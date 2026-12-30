//! **Renommer d'un seul geste, sans jamais écraser** (🐞 116, fiche 342).
//!
//! Regarder si un nom est libre, puis renommer, laisse un trou entre les deux gestes : un fichier
//! posé là entre-temps (une autre fenêtre, un dépôt, la synchronisation d'un nuage) était écrasé
//! en silence. Le système sait refuser lui-même un nom pris, dans le même geste que le renommage :
//! Linux et Android `renameat2(RENAME_NOREPLACE)` (depuis Linux 3.15), le Mac
//! `renamex_np(RENAME_EXCL)` (10.12), Windows `MoveFileExW` sans `MOVEFILE_REPLACE_EXISTING`.
//! Un nom pris rend `ErrorKind::AlreadyExists`, partout.
//!
//! Un système de fichiers qui ne connaît pas ce refus (Linux : `EINVAL` ; Mac : `ENOTSUP`) passe
//! par un lien dur, qui lui non plus n'écrase jamais : le fichier prend son nouveau nom, puis
//! perd l'ancien. Sans lien dur non plus, le renommage est refusé : mieux vaut un nom qui ne
//! change pas qu'un document écrasé.

use std::io;
use std::path::Path;

#[cfg(any(target_os = "linux", target_os = "android"))]
pub(super) fn renommer_exclusif(source: &Path, path: &Path) -> io::Result<()> {
    let (de, vers) = (chaine_c(source)?, chaine_c(path)?);
    // SAFETY: deux chaînes C terminées par un zéro, qui vivent pendant tout l'appel ; AT_FDCWD
    // fait lire les chemins tels quels.
    let fait = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            de.as_ptr(),
            libc::AT_FDCWD,
            vers.as_ptr(),
            libc::RENAME_NOREPLACE as _,
        )
    };
    sinon_par_un_lien(fait, &[libc::EINVAL, libc::ENOSYS], source, path)
}

#[cfg(target_os = "macos")]
pub(super) fn renommer_exclusif(source: &Path, path: &Path) -> io::Result<()> {
    let (de, vers) = (chaine_c(source)?, chaine_c(path)?);
    // SAFETY: deux chaînes C terminées par un zéro, qui vivent pendant tout l'appel.
    let fait = unsafe { libc::renamex_np(de.as_ptr(), vers.as_ptr(), libc::RENAME_EXCL) };
    sinon_par_un_lien(fait, &[libc::ENOTSUP, libc::EINVAL], source, path)
}

/// Les deux noms changent de fichier ensemble (`RENAME_SWAP`, 10.12) ; un disque qui ne le sait pas refuse, et rien ne bouge.
#[cfg(target_os = "macos")]
pub(super) fn echanger(a: &Path, b: &Path) -> io::Result<()> {
    let (de, vers) = (chaine_c(a)?, chaine_c(b)?);
    // SAFETY: deux chaînes C terminées par un zéro, qui vivent pendant tout l'appel.
    match unsafe { libc::renamex_np(de.as_ptr(), vers.as_ptr(), libc::RENAME_SWAP) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Les autres Unix : le lien dur, directement.
#[cfg(all(
    unix,
    not(any(target_os = "linux", target_os = "android", target_os = "macos"))
))]
pub(super) fn renommer_exclusif(source: &Path, path: &Path) -> io::Result<()> {
    par_un_lien(source, path)
}

#[cfg(windows)]
pub(super) fn renommer_exclusif(source: &Path, path: &Path) -> io::Result<()> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};
    let (source, path) = (sans_limite(source), sans_limite(path));
    let (de, vers) = (
        HSTRING::from(source.as_os_str()),
        HSTRING::from(path.as_os_str()),
    );
    // SAFETY: deux chaînes larges terminées par un zéro, qui vivent pendant tout l'appel ; sans
    // MOVEFILE_REPLACE_EXISTING, un nom pris est refusé (ERROR_ALREADY_EXISTS).
    unsafe { MoveFileExW(&de, &vers, MOVEFILE_WRITE_THROUGH) }
        .map_err(|e| io::Error::from_raw_os_error(e.code().0 & 0xFFFF))
}

/// **Ce chemin, sans la limite de 260 caractères** (🐞 472) : la bibliothèque standard la lève pour ses propres gestes, pas
/// pour celui-ci. Son dossier, qui existe, se dit sous sa forme entière (`\\?\C:\…`) ; un disque qui ne sait pas la dire
/// garde le chemin tel quel.
#[cfg(windows)]
fn sans_limite(chemin: &Path) -> std::path::PathBuf {
    let dossier = chemin.parent().filter(|p| !p.as_os_str().is_empty());
    let entier = std::fs::canonicalize(dossier.unwrap_or(Path::new(".")));
    match (entier, chemin.file_name()) {
        (Ok(d), Some(nom)) => d.join(nom),
        _ => chemin.to_path_buf(),
    }
}

#[cfg(unix)]
fn chaine_c(chemin: &Path) -> io::Result<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(chemin.as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "un chemin contient un zéro"))
}

/// Le renommage a réussi ; sinon, si le système de fichiers ne connaît pas le refus (`sans_refus`),
/// le lien dur ; sinon, son erreur.
#[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
fn sinon_par_un_lien(
    fait: libc::c_int,
    sans_refus: &[libc::c_int],
    source: &Path,
    path: &Path,
) -> io::Result<()> {
    if fait == 0 {
        return Ok(());
    }
    let erreur = io::Error::last_os_error();
    match erreur.raw_os_error() {
        Some(code) if sans_refus.contains(&code) => par_un_lien(source, path),
        _ => Err(erreur),
    }
}

/// **Le lien dur, puis l'oubli de l'ancien nom** : `link` refuse un nom pris (POSIX). Si l'ancien
/// nom ne s'efface pas, le nouveau s'efface : rien n'a changé, et on le dit.
#[cfg(unix)]
fn par_un_lien(source: &Path, path: &Path) -> io::Result<()> {
    std::fs::hard_link(source, path)?;
    if let Err(e) = std::fs::remove_file(source) {
        let _ = std::fs::remove_file(path);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bac(nom: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("glucose-exclusif-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("un dossier d'épreuve");
        d
    }

    /// **Un nom pris est refusé par le geste même**, sans qu'on ait regardé avant : la
    /// destination garde ses octets, la source reste.
    #[test]
    fn bug_116_un_nom_pris_est_refuse_d_un_seul_geste() {
        let d = bac("pris");
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::write(&a, b"a").expect("écrire");
        std::fs::write(&b, b"b").expect("écrire");
        let e = renommer_exclusif(&a, &b).expect_err("refusé");
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&b).expect("lire"), b"b", "rien d'écrasé");
        assert!(a.exists(), "la source reste");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Un nom libre : le fichier le prend, et perd l'ancien.
    #[test]
    fn bug_116_un_nom_libre_se_prend() {
        let d = bac("libre");
        let (a, b) = (d.join("a"), d.join("b"));
        std::fs::write(&a, b"a").expect("écrire");
        renommer_exclusif(&a, &b).expect("renommé");
        assert_eq!(std::fs::read(&b).expect("lire"), b"a");
        assert!(!a.exists(), "l'ancien nom n'est plus");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **Le lien dur** (un système de fichiers sans refus) suit la même loi.
    #[cfg(unix)]
    #[test]
    fn bug_116_le_lien_dur_n_ecrase_pas_non_plus() {
        let d = bac("lien");
        let (a, b, c) = (d.join("a"), d.join("b"), d.join("c"));
        std::fs::write(&a, b"a").expect("écrire");
        std::fs::write(&b, b"b").expect("écrire");
        assert!(par_un_lien(&a, &b).is_err());
        assert_eq!(std::fs::read(&b).expect("lire"), b"b", "rien d'écrasé");
        par_un_lien(&a, &c).expect("lié");
        assert!(!a.exists() && c.exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
