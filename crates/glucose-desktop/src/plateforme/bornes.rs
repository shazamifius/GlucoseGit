//! **Un programme qui se borne lui-même** (MINIATURE-2, fiche 518) : sa mémoire et sa durée, confiées
//! au noyau.
//!
//! Un explorateur demande une miniature pour chaque fichier d'un dossier, sans que personne l'ait
//! voulu, et ne pose lui-même aucune limite (GNOME, KDE et XFCE, lus dans leur code). Celles d'ici tiennent
//! quoi que fasse le code borné, un décodeur parti dans une boucle sans fin compris : la mémoire de
//! trop se refuse (`RLIMIT_DATA`), le temps passé l'arrête (`alarm`). Rien ne reste d'un arrêt : ni
//! image à moitié, ni fichier `core`.
//!
//! La mémoire bornée **est** celle de la machine, vue d'ici : [`crate::memoire::Memoire`] la lit, et
//! tout ce qui s'y mesure déjà (l'admission des décodages, la part d'un cache) s'y tient seul.

/// **Borne ce processus**, pour toute sa vie. Une erreur : rien n'est borné, et l'appelant renonce.
#[cfg(target_os = "linux")]
pub fn poser(octets: u64, secondes: u32) -> std::io::Result<()> {
    borner(libc::RLIMIT_CORE, 0)?;
    borner(libc::RLIMIT_DATA, octets)?;
    // SAFETY : `alarm` ne prend qu'un nombre. Son signal, que rien n'attrape, arrête le processus.
    unsafe { libc::alarm(secondes) };
    Ok(())
}

/// Ailleurs, rien ne sait encore borner : on ne dessine pas sans borne.
#[cfg(not(target_os = "linux"))]
pub fn poser(_octets: u64, _secondes: u32) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

/// Abaisse une limite à `valeur`, ou la laisse où elle est si elle est déjà plus basse.
#[cfg(target_os = "linux")]
fn borner(quoi: libc::__rlimit_resource_t, valeur: u64) -> std::io::Result<()> {
    let valeur = lire(quoi)?.min(valeur);
    let limite = libc::rlimit {
        rlim_cur: valeur,
        rlim_max: valeur,
    };
    // SAFETY : la structure est locale et entière ; le noyau ne fait que la lire.
    match unsafe { libc::setrlimit(quoi, &limite) } {
        0 => Ok(()),
        _ => Err(std::io::Error::last_os_error()),
    }
}

#[cfg(target_os = "linux")]
fn lire(quoi: libc::__rlimit_resource_t) -> std::io::Result<u64> {
    let mut limite = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY : la structure est locale ; le noyau n'y écrit que ses deux nombres.
    match unsafe { libc::getrlimit(quoi, &mut limite) } {
        0 => Ok(limite.rlim_cur),
        _ => Err(std::io::Error::last_os_error()),
    }
}

/// **La mémoire que la borne accorde, et ce qu'il en reste**, en octets ; `None` sans borne.
///
/// Ce qui est pris se lit où le noyau le compte pour cette borne (`/proc/self/statm`, sixième
/// nombre) : la mémoire que le processus peut écrire, touchée ou non.
#[cfg(target_os = "linux")]
pub fn accordee() -> Option<(u64, u64)> {
    let borne = lire(libc::RLIMIT_DATA)
        .ok()
        .filter(|b| *b != libc::RLIM_INFINITY)?;
    let compte = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = compte.split_whitespace().nth(5)?.parse().ok()?;
    // SAFETY : `sysconf` ne lit que ce nom.
    let page = u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok()?;
    Some((borne, borne.saturating_sub(pages.saturating_mul(page))))
}
