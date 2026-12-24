//! **La mémoire que le programme a rendue, et que l'allocateur garde** (🐞 310).
//!
//! Un gros travail d'un instant, le dessin d'une vignette, réserve puis rend des dizaines de mégaoctets. L'allocateur d'Android
//! les gardait pour la fois suivante : 48 Mo de plus après avoir quitté un document de photos (fiche 545 § 6). Android ferme
//! d'abord les applications qui pèsent.

/// **Rend au système ce que l'allocateur garde sans s'en servir.** Après un gros travail rare, sur son fil : les réservations
/// suivantes redemandent leurs pages. Sans effet ailleurs que sous Android, ni sur un Android qui ne sait pas le faire (avant 9).
pub fn rendre() {
    #[cfg(target_os = "android")]
    {
        const M_PURGE: libc::c_int = -101;
        type Mallopt = extern "C" fn(libc::c_int, libc::c_int) -> libc::c_int;
        // SAFETY: le nom finit par un zéro. S'il n'est pas nul, ce pointeur est la fonction `mallopt` de la bibliothèque du
        // système, de cette signature depuis Android 8 ; elle ne prend que des nombres, et refuse par 0 une commande inconnue.
        unsafe {
            let mallopt = libc::dlsym(libc::RTLD_DEFAULT, c"mallopt".as_ptr());
            if !mallopt.is_null() {
                std::mem::transmute::<*mut libc::c_void, Mallopt>(mallopt)(M_PURGE, 0);
            }
        }
    }
}
