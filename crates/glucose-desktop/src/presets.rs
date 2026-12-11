//! **Les presets** (PRESET-2, fiche 219 § 3 et 6) : l'interface entière sous un nom — ses
//! raccourcis, ses couleurs, la place de ses tiroirs —, trois couches posées entre celles de
//! Glucose et celles de l'utilisateur. VISION § 3 : *« les presets sont l'interface entière »*.
//!
//! # Comment les meilleurs font
//!
//! Les *Profiles* de VS Code portent réglages, raccourcis et état de l'interface, se choisissent à
//! la palette et s'exportent en un fichier ; un *workspace* de Krita est un fichier qu'on copie.
//! Ici, un preset est un **dossier** — `presets/<nom>/` dans le dossier de l'application, avec
//! `raccourcis.txt`, `theme.txt`, `disposition.txt`, chacun facultatif, au format des couches de
//! Glucose — : l'exporter, c'est copier le dossier. Glucose en porte deux, « Glucose » (aucune
//! couche : l'interface de toujours) et « PureRef » (ses accords, d'après sa liste officielle).
//!
//! **Les couches de l'utilisateur restent au-dessus de tout preset** : un raccourci qu'il change
//! le suit d'un preset à l'autre (chez VS Code, ses réglages appartiennent au profil — plus de
//! choses à tenir, pour un gain qu'il n'a pas demandé). `preset.txt` dit le preset choisi.

use std::path::{Path, PathBuf};

/// Le fichier qui nomme le preset choisi, dans le dossier de l'application.
pub const FICHIER: &str = crate::chemins::PRESET;

/// Le dossier des presets de l'utilisateur, dans celui de l'application.
pub const DOSSIER: &str = crate::chemins::PRESETS;

/// Le nom du preset sans couche : l'interface de Glucose.
pub const GLUCOSE: &str = "Glucose";

/// **Un preset** : son nom et ses trois couches, vides quand il n'en dit rien.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Preset {
    pub nom: String,
    pub raccourcis: String,
    pub theme: String,
    pub disposition: String,
}

/// Ceux que Glucose porte : leur nom, et leurs couches.
const INTEGRES: [(&str, &str, &str, &str); 2] = [
    (GLUCOSE, "", "", ""),
    (
        "PureRef",
        include_str!("../assets/presets/pureref/raccourcis.txt"),
        "",
        "",
    ),
];

impl Preset {
    /// Ce nom est-il celui d'un preset que Glucose porte, à la casse près ? Un des siens sous ce
    /// nom le cacherait — « Glucose » est le chemin du retour.
    pub fn nom_reserve(nom: &str) -> bool {
        INTEGRES.iter().any(|(n, ..)| n.eq_ignore_ascii_case(nom))
    }

    /// L'interface de Glucose, sans couche.
    pub fn de_glucose() -> Self {
        Self {
            nom: GLUCOSE.into(),
            ..Self::default()
        }
    }

    /// **Écrit ce preset dans `dossier`** (PRESET-3, fiche 220) : `dossier/<nom>/` et ses trois
    /// couches — même vides, pour qu'on voie où écrire. Un nom qui ne peut pas nommer un dossier,
    /// sous Linux comme sous Windows, est refusé ; un des siens qui porte déjà ce nom aussi : on
    /// ne récrit pas en silence un preset qu'il a pu écrire à la main. Rien à moitié : un fichier
    /// qui ne s'écrit pas retire le dossier.
    pub fn enregistrer(&self, dossier: &Path) -> Result<PathBuf, String> {
        let nom = self.nom.as_str();
        let interdits = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
        if nom.trim() != nom
            || nom.is_empty()
            || nom.starts_with('.')
            || nom.ends_with('.')
            || nom.contains(interdits)
            || nom.chars().any(char::is_control)
        {
            return Err(format!("« {nom} » ne peut pas nommer un dossier"));
        }
        let ici = dossier.join(nom);
        if ici.exists() {
            return Err(format!("tu as déjà un preset « {nom} »"));
        }
        let couches = [
            (crate::commandes::utilisateur::FICHIER, &self.raccourcis),
            (crate::theme::FICHIER, &self.theme),
            (crate::dock::disposition::FICHIER, &self.disposition),
        ];
        let ecrit = std::fs::create_dir_all(&ici).and_then(|()| {
            couches.iter().try_for_each(|(fichier, texte)| {
                crate::persist::atomic::ecrire_d_un_bloc(&ici.join(fichier), texte.as_bytes())
            })
        });
        match ecrit {
            Ok(()) => Ok(ici),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&ici);
                Err(e.to_string())
            }
        }
    }

    /// **Lit un preset de l'utilisateur** : son dossier, chaque couche absente vide.
    fn lire(dossier: &Path) -> Option<Self> {
        let nom = dossier.file_name()?.to_str()?.to_string();
        let couche = |f: &str| std::fs::read_to_string(dossier.join(f)).unwrap_or_default();
        Some(Self {
            nom,
            raccourcis: couche(crate::commandes::utilisateur::FICHIER),
            theme: couche(crate::theme::FICHIER),
            disposition: couche(crate::dock::disposition::FICHIER),
        })
    }
}

/// **Tous les presets connus** : ceux de Glucose, puis ceux de l'utilisateur (`dossier`, ses
/// sous-dossiers) dans l'ordre de leur nom — un des siens qui porte le nom d'un de Glucose le
/// remplace : c'est le sien.
pub fn connus(dossier: &Path) -> Vec<Preset> {
    let mut siens: Vec<Preset> = std::fs::read_dir(dossier)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().is_dir() && !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| Preset::lire(&e.path()))
        .collect();
    siens.sort_by(|a, b| a.nom.cmp(&b.nom));
    let integres = INTEGRES
        .iter()
        .filter(|(nom, ..)| !siens.iter().any(|s| s.nom == *nom))
        .map(|&(nom, raccourcis, theme, disposition)| Preset {
            nom: nom.into(),
            raccourcis: raccourcis.into(),
            theme: theme.into(),
            disposition: disposition.into(),
        })
        .collect::<Vec<_>>();
    integres.into_iter().chain(siens).collect()
}

#[cfg(test)]
#[path = "presets_tests.rs"]
mod tests;
