//! **Pousser un fichier jusqu'au disque**, d'un seul endroit (🐞 288).
//!
//! Un système refuse de deux façons. « Le disque est plein, la clé est partie » : rien n'est gardé, et l'écriture attend.
//! « Je ne sais pas faire » : les octets sont pris, c'est la demande qu'il ne connaît pas. Sur un Mac, Rust demande
//! `F_FULLFSYNC`, qu'un partage réseau (SMB) ne connaît pas ; Go et SQLite se rabattent alors sur le `fsync` ordinaire, Rust non
//! (golang/go#64215). Prise pour un refus, cette réponse reprenait chaque geste au fichier, et il n'y revenait jamais.
//!
//! Clippy interdit `sync_all` et `sync_data` partout ailleurs (`clippy.toml`).

use std::fs::File;
use std::io::{Error, ErrorKind, Result};

/// Ses octets et tout ce que le système sait de lui : un fichier neuf, un dossier.
#[expect(clippy::disallowed_methods, reason = "le seul endroit qui pousse")]
pub fn tout(fichier: &File) -> Result<()> {
    au_mieux(
        || simuler().unwrap_or_else(|| fichier.sync_all()),
        || ordinaire(fichier),
    )
}

/// Ses octets, et de quoi les relire : ce qu'on ajoute à la suite d'un fichier.
#[expect(clippy::disallowed_methods, reason = "le seul endroit qui pousse")]
pub fn son_contenu(fichier: &File) -> Result<()> {
    au_mieux(
        || simuler().unwrap_or_else(|| fichier.sync_data()),
        || ordinaire(fichier),
    )
}

/// La demande la plus forte ; ce système ne la connaît pas, l'ordinaire ; ni l'une ni l'autre, il a pris les octets et ne
/// promettra jamais mieux. **Un vrai refus reste un refus**, et ne se redemande pas : le système peut l'oublier entre-temps.
fn au_mieux(
    forte: impl FnOnce() -> Result<()>,
    ordinaire: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let fait = forte();
    if !ne_sait_pas(&fait) {
        return fait;
    }
    let fait = ordinaire();
    match ne_sait_pas(&fait) {
        true => Ok(()),
        false => fait,
    }
}

fn ne_sait_pas(fait: &Result<()>) -> bool {
    let inconnue = |e: &Error| {
        #[cfg(unix)]
        let dit = [
            libc::ENOTSUP,
            libc::EOPNOTSUPP,
            libc::ENOSYS,
            libc::ENOTTY,
            libc::EINVAL,
        ];
        #[cfg(not(unix))]
        let dit: [i32; 0] = [];
        e.kind() == ErrorKind::Unsupported || e.raw_os_error().is_some_and(|n| dit.contains(&n))
    };
    fait.as_ref().is_err_and(inconnue)
}

#[cfg(unix)]
fn ordinaire(fichier: &File) -> Result<()> {
    use std::os::fd::AsRawFd;
    loop {
        // SAFETY: le descripteur vient d'un fichier ouvert, qui vit plus longtemps que l'appel ; `fsync` n'écrit rien chez nous.
        if unsafe { libc::fsync(fichier.as_raw_fd()) } == 0 {
            return Ok(());
        }
        let e = Error::last_os_error();
        if e.kind() != ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// Windows n'a qu'une demande : qui ne la connaît pas n'en a pas d'autre.
#[cfg(not(unix))]
fn ordinaire(_: &File) -> Result<()> {
    Err(ErrorKind::Unsupported.into())
}

#[cfg(test)]
thread_local! {
    /// **Les épreuves seules** : sur ce fil, la demande forte est inconnue, comme sur un partage réseau vu d'un Mac.
    pub(super) static INCONNUE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn simuler() -> Option<Result<()>> {
    #[cfg(test)]
    if INCONNUE.get() {
        return Some(Err(ErrorKind::Unsupported.into()));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dit(sorte: ErrorKind) -> Result<()> {
        Err(sorte.into())
    }

    /// Une demande inconnue se rabat sur l'ordinaire ; un vrai refus, de l'une ou de l'autre, reste un refus.
    #[test]
    fn pousser_288_ne_pas_savoir_n_est_pas_refuser() {
        let inconnue = || dit(ErrorKind::Unsupported);
        assert!(au_mieux(inconnue, || Ok(())).is_ok());
        assert!(au_mieux(inconnue, inconnue).is_ok());
        let plein = au_mieux(inconnue, || dit(ErrorKind::StorageFull));
        assert_eq!(plein.unwrap_err().kind(), ErrorKind::StorageFull);
        for refus in [
            ErrorKind::StorageFull,
            ErrorKind::BrokenPipe,
            ErrorKind::Other,
        ] {
            let fait = au_mieux(|| dit(refus), || panic!("un refus ne se redemande pas"));
            assert_eq!(fait.unwrap_err().kind(), refus);
        }
    }

    /// Les nombres que les systèmes rendent, et non notre idée d'eux.
    #[cfg(unix)]
    #[test]
    fn pousser_288_les_nombres_du_systeme() {
        let nombre = |n| Err(Error::from_raw_os_error(n));
        for n in [
            libc::ENOTSUP,
            libc::EOPNOTSUPP,
            libc::ENOSYS,
            libc::ENOTTY,
            libc::EINVAL,
        ] {
            assert!(ne_sait_pas(&nombre(n)), "{n}");
        }
        for n in [
            libc::ENOSPC,
            libc::EIO,
            libc::EDQUOT,
            libc::EROFS,
            libc::ENXIO,
            libc::EBADF,
        ] {
            assert!(!ne_sait_pas(&nombre(n)), "{n}");
        }
    }

    #[test]
    fn pousser_288_un_vrai_fichier_se_pousse_des_deux_facons() {
        let d = crate::epreuve::Dossier::nouveau("pousser-288");
        let f = File::create(d.join("f")).unwrap();
        for inconnue in [false, true] {
            INCONNUE.set(inconnue);
            assert!(tout(&f).is_ok() && son_contenu(&f).is_ok());
        }
        INCONNUE.set(false);
    }
}
