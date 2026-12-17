//! **Les champs des lignes les plus longues** : l'épisode, la mémoire, le début d'une session, la
//! sortie qu'Android a gardée — extraits d'[`super`] pour qu'il tienne sous les 600 lignes.

use super::{Champ, Enregistrement};

impl Enregistrement {
    /// Les champs d'un épisode : ses images, et leur travail sans l'attente de l'écran (🐞 164).
    pub(super) fn champs_de_l_episode(&self) -> Vec<(&'static str, Champ)> {
        use Champ::{Entier, Nom};
        match *self {
            Self::Episode {
                instant_ms,
                duree_ms,
                geste,
                images,
                median_us,
                p99_us,
                pire_us,
                travail_us: (travail_median, travail_p99),
                retard_main_us,
                frappe,
            } => [
                ("instant_ms", Entier(instant_ms)),
                ("duree_ms", Entier(duree_ms)),
                ("geste", Nom(geste)),
                ("images", Entier(images)),
                ("median_us", Entier(u64::from(median_us))),
                ("p99_us", Entier(u64::from(p99_us))),
                ("pire_us", Entier(u64::from(pire_us))),
                ("travail_median_us", Entier(u64::from(travail_median))),
                ("travail_p99_us", Entier(u64::from(travail_p99))),
            ]
            .into_iter()
            .chain(retard_main_us.into_iter().flat_map(|(median, pire)| {
                [
                    ("retard_main_median_us", Entier(u64::from(median))),
                    ("retard_main_pire_us", Entier(u64::from(pire))),
                ]
            }))
            .chain(frappe.into_iter().flat_map(|f| {
                [
                    ("frappes", Entier(f.frappes)),
                    ("frappe_median_us", Entier(u64::from(f.median_us))),
                    ("frappe_p99_us", Entier(u64::from(f.p99_us))),
                    ("frappe_pire_us", Entier(u64::from(f.pire_us))),
                    ("caracteres_max", Entier(f.caracteres_max)),
                ]
            }))
            .collect(),
            _ => Vec::new(),
        }
    }

    /// Les champs des deux lignes de la mémoire (MEMOIRE-1, 2).
    pub(super) fn champs_de_la_memoire(&self) -> Vec<(&'static str, Champ)> {
        use Champ::{Booleen, Entier};
        match *self {
            Self::Memoire {
                instant_ms,
                occupation,
            } => occupation.champs(instant_ms),
            Self::AlerteMemoire {
                instant_ms,
                arriere_plan,
            } => vec![
                ("instant_ms", Entier(instant_ms)),
                ("arriere_plan", Booleen(arriere_plan)),
            ],
            _ => Vec::new(),
        }
    }

    /// Les champs du début d'une session : ce qui tourne, quand, et depuis quand l'appareil est
    /// allumé.
    pub(super) fn champs_du_debut(&self) -> Vec<(&'static str, Champ)> {
        use Champ::{Entier, Nom};
        let Self::Debut {
            epoque_ms,
            version,
            systeme,
            architecture,
            demarrage_appareil_ms,
        } = *self
        else {
            return Vec::new();
        };
        vec![
            ("epoque_ms", Entier(epoque_ms)),
            ("version", Nom(version)),
            ("systeme", Nom(systeme)),
            ("architecture", Nom(architecture)),
            ("demarrage_appareil_ms", demarrage_appareil_ms.into()),
        ]
    }
}

/// Les champs de la ligne `sortie` (SORTIE-1, fiche 72).
pub(super) fn champs_de_la_sortie(
    instant_ms: u64,
    f: &super::super::sortie::Fermeture,
) -> Vec<(&'static str, Champ)> {
    use Champ::{Entier, Nom};
    vec![
        ("instant_ms", Entier(instant_ms)),
        ("raison", Nom(f.raison)),
        ("statut", f.statut.into()),
        ("importance", Entier(f.importance)),
        ("pss_mo", Entier(f.pss_mo)),
        ("rss_mo", Entier(f.rss_mo)),
    ]
}
