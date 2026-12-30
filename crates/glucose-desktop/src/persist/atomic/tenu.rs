//! **Prendre la place d'un fichier qu'un autre tient un instant** (🐞 472). Sous Windows, un antivirus, un indexeur ou la
//! synchronisation d'un nuage ouvre chaque fichier neuf pour le lire ; le renommage qui tombe pendant ce temps est refusé,
//! et l'export entier était jeté. On attend donc qu'il le lâche, un peu plus à chaque essai.

use std::io;
use std::path::Path;

/// Pose le voisin à la place de `path`.
#[cfg(not(windows))]
pub(super) fn patienter(_path: &Path, poser: impl Fn() -> io::Result<()>) -> io::Result<()> {
    poser()
}

#[cfg(windows)]
pub(super) fn patienter(path: &Path, poser: impl Fn() -> io::Result<()>) -> io::Result<()> {
    use std::time::Duration;
    // 10, 20, 40… 640 ms : un peu plus d'une seconde en tout, puis le refus se dit.
    let mut attentes = (0..7).map(|n| Duration::from_millis(10 << n));
    loop {
        match poser() {
            Err(e) if passager(&e, path) => match attentes.next() {
                Some(attente) => std::thread::sleep(attente),
                None => return Err(e),
            },
            dit => return dit,
        }
    }
}

/// **Un refus qui passera** : le fichier est tenu. Windows dit « accès refusé » pour une destination tenue comme pour une
/// destination en lecture seule, ou un dossier : ces deux-là n'attendent rien.
#[cfg(windows)]
fn passager(e: &io::Error, path: &Path) -> bool {
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DENIED, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION,
    };
    let code = e.raw_os_error().map(|c| c as u32);
    let definitif =
        || std::fs::metadata(path).is_ok_and(|m| m.is_dir() || m.permissions().readonly());
    code == Some(ERROR_SHARING_VIOLATION.0)
        || code == Some(ERROR_LOCK_VIOLATION.0)
        || (code == Some(ERROR_ACCESS_DENIED.0) && !definitif())
}

#[cfg(test)]
mod tests {
    use crate::persist::atomic::{ecrire_d_un_bloc, renommer_sans_ecraser};

    /// **🐞 472 — un nom très long s'écrit** : le voisin, plus long que lui, dépassait ce qu'un nom peut faire.
    #[test]
    fn bug_472_un_nom_tres_long_s_ecrit() {
        let d = crate::epreuve::Dossier::nouveau("atomique-472-nom");
        for nom in ["n".repeat(255), format!("{}.md", "é".repeat(126))] {
            let path = d.join(&nom);
            ecrire_d_un_bloc(&path, b"un").expect("posé");
            ecrire_d_un_bloc(&path, b"deux").expect("remplacé");
            assert_eq!(std::fs::read(&path).expect("lu"), b"deux");
            std::fs::remove_file(&path).expect("rien d'autre que lui");
        }
        let reste = std::fs::read_dir(d.join(".")).expect("lu").count();
        assert_eq!(reste, 0, "aucun voisin");
    }

    /// **🐞 472 — au bout d'un chemin profond, on renomme aussi** : Windows s'arrêtait à 260 caractères.
    #[test]
    fn bug_472_un_chemin_profond_se_renomme() {
        let d = crate::epreuve::Dossier::nouveau("atomique-472-profond");
        let fond = (0..6).fold(d.join("p"), |c, _| c.join("p".repeat(60)));
        std::fs::create_dir_all(&fond).expect("les dossiers");
        let (a, b) = (fond.join("a.glucose"), fond.join("b.glucose"));
        ecrire_d_un_bloc(&a, b"moi").expect("posé");
        renommer_sans_ecraser(&a, &b).expect("renommé");
        assert_eq!(std::fs::read(&b).expect("lu"), b"moi");
        ecrire_d_un_bloc(&a, b"autre").expect("posé");
        let e = renommer_sans_ecraser(&a, &b).expect_err("pris");
        assert_eq!(e.kind(), std::io::ErrorKind::AlreadyExists);
    }

    /// **🐞 472 — un antivirus lit la destination** : l'écriture attend qu'il la lâche, au lieu d'échouer.
    #[cfg(windows)]
    #[test]
    fn bug_472_un_fichier_tenu_un_instant_se_remplace() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = crate::epreuve::Dossier::nouveau("atomique-472-tenu");
        let path = d.join("export.png");
        ecrire_d_un_bloc(&path, b"avant").expect("posé");
        // Partagé en lecture seulement (`FILE_SHARE_READ`) : ni l'écrire, ni le remplacer.
        let tenu = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path);
        let tenu = tenu.expect("tenu");
        std::fs::rename(d.join("rien"), &path).expect_err("rien à renommer");
        let lacher = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            drop(tenu);
        });
        ecrire_d_un_bloc(&path, b"apres").expect("il a attendu");
        lacher.join().expect("lâché");
        assert_eq!(std::fs::read(&path).expect("lu"), b"apres");
    }

    /// Une destination en lecture seule ne sera jamais lâchée : son refus ne se fait pas attendre.
    #[cfg(windows)]
    #[test]
    fn bug_472_une_destination_en_lecture_seule_refuse_sans_attendre() {
        let d = crate::epreuve::Dossier::nouveau("atomique-472-seule");
        let path = d.join("seule.png");
        std::fs::create_dir(&path).expect("un dossier à sa place");
        let e = std::fs::rename(d.join("absent"), &path).expect_err("refusé");
        assert!(!super::passager(&e, &path));
        let refus = std::io::Error::from_raw_os_error(5);
        assert!(!super::passager(&refus, &path), "un dossier");
        assert!(super::passager(&refus, &d.join("libre")), "un fichier tenu");
    }
}
