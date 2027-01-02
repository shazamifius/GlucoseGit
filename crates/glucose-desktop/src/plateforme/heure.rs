//! **L'heure que montre l'horloge de l'utilisateur**, pour un instant donné.
//!
//! Un jalon de la Time Machine disait « il y a 3 h » ; il demande **la date exacte** (registre de
//! Tauri, entrée 12). Un instant du document est en millisecondes Unix, donc en temps universel :
//! l'écrire à l'heure locale demande le fuseau **et la règle d'heure d'été de cette date-là** —
//! un jalon posé en juillet, relu en décembre, garde son heure d'été. Seul le système la connaît,
//! pour chaque date passée : c'est ce que `SystemTimeToTzSpecificLocalTime` fait sous Windows.
//!
//! Sous Linux, Android et Mac, `localtime_r` (fiche 58). Ailleurs, sans fuseau connu,
//! `None`, et le panneau garde la durée relative, qui reste vraie.

/// Une date et une heure locales, à la minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeureLocale {
    pub annee: u16,
    pub mois: u8,
    pub jour: u8,
    pub heure: u8,
    pub minute: u8,
}

impl std::fmt::Display for HeureLocale {
    /// Le style court de `fr-FR`, celui des dates de Glucose Tauri : `25/09/2026 22:19`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{:02}/{:02}/{} {:02}:{:02}",
            self.jour, self.mois, self.annee, self.heure, self.minute
        )
    }
}

const MOIS: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

impl HeureLocale {
    /// Le jour tel qu'on le dit, et qu'un nom de fichier l'accepte : « 1er janvier 2027 ».
    pub fn jour_en_mots(&self) -> String {
        let premier = if self.jour == 1 { "er" } else { "" };
        let mois = MOIS.get(usize::from(self.mois).wrapping_sub(1));
        let mois = mois.copied().unwrap_or_default();
        format!("{}{premier} {mois} {}", self.jour, self.annee)
    }
}

/// La date de l'instant `secondes` (depuis 1970) à l'horloge de l'utilisateur : `25/09/2026`.
pub fn date_locale(secondes: u64) -> Option<String> {
    let h = heure_locale(i64::try_from(secondes).ok()?.checked_mul(1000)?)?;
    Some(format!("{:02}/{:02}/{}", h.jour, h.mois, h.annee))
}

/// Un jour, en secondes.
const JOUR: u64 = 86_400;

/// **Combien de fois minuit a sonné** de l'instant `avant` à l'instant `apres` (secondes depuis
/// 1970), à l'horloge de l'utilisateur : hier soir est à un jour de ce matin. Sans fuseau connu,
/// le minuit du temps universel.
pub fn jours_entre(avant: u64, apres: u64) -> u64 {
    jours_ronds(minuit(apres).saturating_sub(minuit(avant)))
}

/// **Le minuit d'où part la journée de cet instant** (secondes depuis 1970), à l'horloge de l'utilisateur.
pub fn minuit(t: u64) -> u64 {
    let ici = i64::try_from(t).ok().and_then(|s| s.checked_mul(1000));
    let ecoulees = ici.and_then(heure_locale).map_or(t % JOUR, |h| {
        u64::from(h.heure) * 3600 + u64::from(h.minute) * 60 + t % 60
    });
    t.saturating_sub(ecoulees)
}

/// Les jours entre deux minuits : celui où l'heure change dure 23 ou 25 heures.
fn jours_ronds(secondes: u64) -> u64 {
    (secondes + JOUR / 2) / JOUR
}

/// L'heure locale de l'instant `instant_ms` (millisecondes Unix), ou `None` si le système ne
/// la donne pas.
pub fn heure_locale(instant_ms: i64) -> Option<HeureLocale> {
    imp::heure_locale(instant_ms)
}

#[cfg(windows)]
mod imp {
    use super::HeureLocale;
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

    /// Du 1er janvier 1601 (l'origine de Windows) au 1er janvier 1970, en centaines de
    /// nanosecondes : 369 ans, dont 89 bissextiles.
    const DE_1601_A_1970: i64 = 116_444_736_000_000_000;

    pub(super) fn heure_locale(instant_ms: i64) -> Option<HeureLocale> {
        let t = instant_ms
            .checked_mul(10_000)?
            .checked_add(DE_1601_A_1970)?;
        let t = u64::try_from(t).ok()?;
        let ft = FILETIME {
            dwLowDateTime: t as u32,
            dwHighDateTime: (t >> 32) as u32,
        };
        let mut utc = SYSTEMTIME::default();
        let mut local = SYSTEMTIME::default();
        // SAFETY: les deux appels lisent et écrivent des structures possédées ici, vivantes
        // pendant l'appel ; `None` demande le fuseau courant du système.
        unsafe {
            FileTimeToSystemTime(&ft, &mut utc).ok()?;
            SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).ok()?;
        }
        Some(HeureLocale {
            annee: local.wYear,
            mois: u8::try_from(local.wMonth).ok()?,
            jour: u8::try_from(local.wDay).ok()?,
            heure: u8::try_from(local.wHour).ok()?,
            minute: u8::try_from(local.wMinute).ok()?,
        })
    }
}

/// Linux, Android et Mac : `localtime_r`, qui lit le fuseau du système et sa règle d'heure d'été
/// pour cette date-là (Android : le réglage `persist.sys.timezone`, lu par sa bibliothèque C).
#[cfg(any(target_os = "linux", target_os = "android", target_os = "macos"))]
mod imp {
    use super::HeureLocale;

    pub(super) fn heure_locale(instant_ms: i64) -> Option<HeureLocale> {
        let secondes = libc::time_t::try_from(instant_ms.div_euclid(1000)).ok()?;
        // SAFETY: `tm` est une structure de nombres, valide à zéro ; `localtime_r` n'écrit que
        // dans elle, et ne garde aucun des deux pointeurs.
        let mut tm: libc::tm = unsafe { std::mem::zeroed() };
        // SAFETY: `secondes` et `tm` sont locales et vivent pendant l'appel.
        if unsafe { libc::localtime_r(&secondes, &mut tm) }.is_null() {
            return None;
        }
        Some(HeureLocale {
            annee: u16::try_from(tm.tm_year + 1900).ok()?,
            mois: u8::try_from(tm.tm_mon + 1).ok()?,
            jour: u8::try_from(tm.tm_mday).ok()?,
            heure: u8::try_from(tm.tm_hour).ok()?,
            minute: u8::try_from(tm.tm_min).ok()?,
        })
    }
}

#[cfg(not(any(
    windows,
    target_os = "linux",
    target_os = "android",
    target_os = "macos"
)))]
mod imp {
    pub(super) fn heure_locale(_instant_ms: i64) -> Option<super::HeureLocale> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Hier soir est à un jour de ce matin**, même à une heure d'écart — compter les secondes
    /// dirait zéro jour ; deux instants d'une même journée sont à zéro, une horloge reculée aussi.
    #[test]
    fn acces_56_les_jours_se_comptent_a_minuit() {
        const MIDI: u64 = 1_798_027_200;
        let h = heure_locale(MIDI as i64 * 1000).expect("une heure locale");
        let minuit = MIDI - u64::from(h.heure) * 3600 - u64::from(h.minute) * 60;
        assert_eq!(jours_entre(minuit - 1800, minuit + 1800), 1);
        assert_eq!(jours_entre(minuit, minuit + JOUR - 1), 0);
        assert_eq!(jours_entre(MIDI, MIDI + 40 * JOUR), 40);
        assert_eq!(jours_entre(MIDI + 40 * JOUR, MIDI), 0);
        // Le jour où l'heure change dure 23 ou 25 heures.
        assert_eq!((jours_ronds(23 * 3600), jours_ronds(25 * 3600)), (1, 1));
    }

    /// Le format est celui de Tauri, zéros compris.
    #[test]
    fn test_une_heure_s_ecrit_au_style_court_francais() {
        let h = HeureLocale {
            annee: 2026,
            mois: 9,
            jour: 5,
            heure: 8,
            minute: 3,
        };
        assert_eq!(h.to_string(), "05/09/2026 08:03");
        assert_eq!(h.jour_en_mots(), "5 septembre 2026");
        let premier = HeureLocale {
            annee: 2027,
            mois: 1,
            jour: 1,
            ..h
        };
        assert_eq!(premier.jour_en_mots(), "1er janvier 2027");
    }

    /// **L'instant se lit à l'heure locale** — confronté à un autre chemin du système :
    /// l'heure que `GetLocalTime` donne maintenant doit être celle que la conversion donne de
    /// l'instant présent, à la minute. Une conversion qui rendrait le temps universel ne
    /// passerait que sur une machine réglée sur Greenwich.
    #[cfg(windows)]
    #[test]
    fn test_l_instant_present_se_lit_comme_l_horloge_du_systeme() {
        use windows::Win32::System::SystemInformation::GetLocalTime;
        let maintenant = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("apres 1970")
            .as_millis() as i64;
        // SAFETY: l'appel ne fait que rendre une structure par valeur.
        let horloge = unsafe { GetLocalTime() };
        let converti = heure_locale(maintenant).expect("Windows connaît son fuseau");
        let minutes = |h: u16, m: u16| i32::from(h) * 60 + i32::from(m);
        let ecart = minutes(u16::from(converti.heure), u16::from(converti.minute))
            - minutes(horloge.wHour, horloge.wMinute);
        assert!(
            ecart.abs() <= 1 || ecart.abs() >= 1439,
            "la conversion dit {converti}, l'horloge {:02}:{:02}",
            horloge.wHour,
            horloge.wMinute
        );
        assert_eq!(
            (
                converti.annee,
                u16::from(converti.mois),
                u16::from(converti.jour)
            ),
            (horloge.wYear, horloge.wMonth, horloge.wDay),
            "{converti}"
        );
    }
}
