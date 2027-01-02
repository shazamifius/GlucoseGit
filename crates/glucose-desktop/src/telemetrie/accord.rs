//! **L'accord de cette machine** : a-t-on répondu, et quoi — et l'identifiant tiré au hasard qui
//! relie ses sessions entre elles, sans rien dire de la personne.
//!
//! Un fichier de quelques lignes dans le dossier de l'application, lisible par n'importe qui :
//!
//! ```text
//! envoyer=oui
//! vue=oui
//! installation=3f9c0d…
//! depuis=1798660000000
//! ```
//!
//! # 🐞 513 — un « oui » ne vaut que pour la suite
//!
//! `depuis` est l'instant où commence la session pendant laquelle on a dit oui. Une session commencée avant ne part jamais :
//! elle s'est écrite sous un « non », ou avant toute réponse. Un accord d'avant cette ligne n'en a pas : ses sessions
//! attendaient déjà sous un « oui ».
//!
//! # VUE-1 — une réponse que personne n'a donnée n'en est pas une (fiche 56)
//!
//! Sous Android, avant la question dessinée (QUESTION-1), le dialogue du système n'existait
//! pas et répondait « non » — et ce refus s'écrivait comme si quelqu'un l'avait donné. Toute
//! réponse s'écrit désormais avec `vue=oui` ; sous Android, une réponse qui ne la porte pas
//! est celle que Glucose a donnée à sa place, et la question se repose.

use std::path::Path;

/// Le nom du fichier, dans le dossier de l'application.
pub const FICHIER: &str = "telemetrie.txt";

/// Ce que cette machine a répondu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Accord {
    /// `None` tant que personne n'a répondu.
    pub envoyer: Option<bool>,
    /// 32 chiffres hexadécimaux, tirés au hasard.
    pub installation: String,
    /// Le « oui » vaut pour les sessions commencées à cet instant ou après, en millisecondes d'époque.
    pub depuis: u64,
}

impl Accord {
    /// **Lit l'accord** ; ce qui manque ou ne se reconnaît pas n'est pas une réponse, et un
    /// identifiant qui manque se tire au hasard.
    pub fn lire(texte: &str) -> Self {
        Self::lire_ici(texte, cfg!(target_os = "android"))
    }

    /// [`Self::lire`], sur un système qui a ses dialogues ou non (VUE-1).
    pub(crate) fn lire_ici(texte: &str, sans_dialogues: bool) -> Self {
        let valeur = |cle: &str| {
            texte
                .lines()
                .find_map(|l| l.trim().strip_prefix(cle)?.strip_prefix('='))
                .map(str::trim)
        };
        let envoyer = match valeur("envoyer") {
            Some("oui") => Some(true),
            Some("non") => Some(false),
            _ => None,
        };
        let vue = valeur("vue") == Some("oui");
        let envoyer = envoyer.filter(|_| vue || !sans_dialogues);
        let installation = valeur("installation")
            .filter(|i| est_un_identifiant(i))
            .map_or_else(nouvel_identifiant, str::to_string);
        let depuis = valeur("depuis").and_then(|d| d.parse().ok());
        Self {
            envoyer,
            installation,
            depuis: depuis.unwrap_or(0),
        }
    }

    /// **La session de cette clé peut-elle partir ?** (🐞 513) Les clés portent le début de leur session, à largeur fixe : elles
    /// se rangent comme lui.
    pub fn couvre(&self, cle: &str) -> bool {
        self.envoyer == Some(true) && *cle >= *crate::boite_noire::fichiers::cle(self.depuis, 0)
    }

    /// [`Self::couvre`], d'une session qui a commencé à cet instant.
    pub fn couvre_depuis(&self, debut_ms: u64) -> bool {
        self.couvre(&crate::boite_noire::fichiers::cle(debut_ms, 0))
    }

    /// Un « oui » donné avant toute session, retenu dans ce dossier.
    #[cfg(test)]
    pub(crate) fn donner(dossier: &Path) {
        let mut a = Self::charger(dossier);
        (a.envoyer, a.depuis) = (Some(true), 0);
        a.retenir(dossier).expect("retenu");
    }

    /// **Est-ce encore la réponse de cette machine ?** Un « non » donné depuis a tiré un autre identifiant (🐞 521).
    pub fn tient_encore(&self, dossier: &Path) -> bool {
        let relu = Self::charger(dossier);
        relu.envoyer == Some(true) && relu.installation == self.installation
    }

    /// Le texte du fichier.
    pub fn ecrire(&self) -> String {
        let envoyer = match self.envoyer {
            Some(true) => "oui",
            Some(false) => "non",
            None => "",
        };
        let vue = if self.envoyer.is_some() { "oui" } else { "" };
        format!(
            "envoyer={envoyer}\nvue={vue}\ninstallation={}\ndepuis={}\n",
            self.installation, self.depuis
        )
    }

    /// L'accord de cette machine, ou aucun s'il n'y a pas encore de fichier.
    pub fn charger(dossier: &Path) -> Self {
        Self::lire(&std::fs::read_to_string(dossier.join(FICHIER)).unwrap_or_default())
    }

    /// **Le retient** pour les lancements suivants.
    pub fn retenir(&self, dossier: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dossier)?;
        std::fs::write(dossier.join(FICHIER), self.ecrire())
    }
}

/// Un identifiant : 32 chiffres hexadécimaux en minuscules — ce que le serveur accepte.
pub fn est_un_identifiant(s: &str) -> bool {
    s.len() == 32
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// **Un identifiant tiré au hasard**, 128 bits.
///
/// Le hasard est celui que le système donne à la bibliothèque standard pour ses tables de
/// hachage (`RandomState`, dont les clés viennent du générateur du système à chaque fil) :
/// deux états, deux nombres de 64 bits — aucune caisse de plus pour un identifiant qui ne
/// protège rien et ne doit que ne pas se répéter.
pub fn nouvel_identifiant() -> String {
    use std::hash::{BuildHasher, Hasher};
    let tirer = || {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos()),
        );
        h.finish()
    };
    format!("{:016x}{:016x}", tirer(), tirer())
}
