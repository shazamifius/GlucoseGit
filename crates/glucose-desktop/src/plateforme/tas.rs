//! **La mémoire que le programme a rendue, et que l'allocateur garde** (🐞 310).
//!
//! Un gros travail d'un instant, le dessin d'une vignette, réserve puis rend des dizaines de mégaoctets. L'allocateur d'Android
//! les gardait pour la fois suivante : 48 Mo de plus après avoir quitté un document de photos (fiche 545 § 6). Android ferme
//! d'abord les applications qui pèsent.

/// **Rend au système ce que l'allocateur garde sans s'en servir.** Après un gros travail rare, sur son fil : les réservations
/// suivantes redemandent leurs pages. Sans effet ailleurs que sous Android et Linux, ni sur un Android qui ne sait pas le faire
/// (avant 9).
///
/// Sous Linux, cent mille textes rouverts gardaient 353 Mo pour 98 qui vivaient (fiche 740). Le tas s'y rend en vingt
/// millisecondes, pendant lesquelles un autre fil qui demande de la mémoire attend.
pub fn rendre() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // SAFETY: la fonction de la glibc ne prend qu'un nombre, et se garde elle-même des autres fils.
        unsafe { libc::malloc_trim(0) };
    }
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

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    /// Ce que ce programme tient pour lui seul, en Mo.
    fn a_lui() -> f64 {
        let dit = std::fs::read_to_string("/proc/self/status").expect("Linux");
        let ligne = dit.lines().find_map(|l| l.strip_prefix("RssAnon:"));
        let ko = ligne.and_then(|l| l.split_whitespace().next()?.parse::<f64>().ok());
        ko.expect("RssAnon") / 1024.0
    }

    const SEULE: &str = "GLUCOSE_TAS_D_EPREUVE";

    /// **Des trous entre deux morceaux qui vivent** : l'allocateur ne les rend pas de lui-même, `rendre` si. Elle se mesure dans un
    /// programme à elle : à côté des autres épreuves, ce qu'elles prenaient pendant ce temps la faisait tomber.
    #[test]
    fn tas_740_les_trous_reviennent_au_systeme() {
        let fini = std::process::Command::new(std::env::current_exe().expect("l'épreuve"))
            .args([
                "--exact",
                "plateforme::tas::tests::les_trous_d_un_programme_seul",
            ])
            .args(["--ignored", "--test-threads=1", "--nocapture"])
            .env(SEULE, "1")
            .output()
            .expect("le programme seul");
        let dit = String::from_utf8_lossy(&fini.stdout);
        // Un nom d'épreuve qui change ne lancerait rien, et tout passerait.
        assert!(
            fini.status.success() && dit.contains("1 passed"),
            "{dit}{}",
            String::from_utf8_lossy(&fini.stderr)
        );
    }

    /// Les morceaux sont trop petits pour avoir leur place à part, et un sur mille reste : aucun bout du tas n'est libre d'un tenant.
    #[test]
    #[ignore = "lancée seule par tas_740_les_trous_reviennent_au_systeme"]
    fn les_trous_d_un_programme_seul() {
        if std::env::var_os(SEULE).is_none() {
            return;
        }
        let mut tous: Vec<Option<Vec<u8>>> = (0..200_000).map(|_| Some(vec![1; 1000])).collect();
        for (i, m) in tous.iter_mut().enumerate() {
            if i % 1000 != 0 {
                *m = None;
            }
        }
        let avant = a_lui();
        super::rendre();
        let rendu = avant - a_lui();
        assert!(tous.iter().flatten().count() == 200);
        // Deux cents de libres, moins les pages des morceaux qui restent.
        assert!(rendu > 150.0, "rendu : {rendu} Mo sur {avant}");
    }

    /// La relecture du passé rend sa place, une fois le lecteur et les repères lâchés.
    #[test]
    fn tas_740_la_relecture_rend_sa_place() {
        let source = include_str!("../persist/poussees.rs");
        let lu = source.find("= lire(fichier, reperes, gestes)");
        let rendu = source.find("crate::plateforme::tas::rendre();");
        assert!(lu.expect("lue") < rendu.expect("rendue"));
        // Sous Android l'appel ne rendait rien : il ne s'y compile pas.
        let ailleurs = source.find(
            "#[cfg(not(target_os = \"android\"))]\n            crate::plateforme::tas::rendre();",
        );
        assert!(ailleurs.is_some(), "Android l'appelle aussi");
    }
}
