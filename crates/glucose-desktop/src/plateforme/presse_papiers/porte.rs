//! **Ce que porte le presse-papiers, demandé sans le lire** : ni message d'Android, ni attente d'une autre application.

/// **Porte-t-il un texte ?** Demandé sans le lire (🐞 445) : ni message d'Android, ni attente d'une autre application. Où le
/// système ne sait pas le dire ainsi (X11, macOS), `None`.
pub fn porte_un_texte() -> Option<bool> {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    return super::super::selection_wayland::actif()
        .then(super::super::selection_wayland::porte_un_texte);
    #[cfg(windows)]
    return Some(super::imp::porte_un_texte());
    #[cfg(target_os = "macos")]
    return None;
    #[cfg(target_os = "android")]
    Some(super::telephone::porte_un_texte())
}

/// **Porte-t-il de quoi coller** : un texte, une image, des fichiers, un lot de Glucose ? Sans le lire non plus (fiche 744).
pub fn porte_quelque_chose() -> Option<bool> {
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "android"))))]
    return (super::super::selection_wayland::actif())
        .then(super::super::selection_wayland::porte_quelque_chose)
        .flatten();
    #[cfg(windows)]
    return Some(super::imp::porte_quelque_chose());
    #[cfg(target_os = "macos")]
    return None;
    #[cfg(target_os = "android")]
    Some(super::telephone::porte_quelque_chose())
}
