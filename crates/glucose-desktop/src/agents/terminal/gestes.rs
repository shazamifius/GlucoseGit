//! **Les gestes sans fenêtre** (TERMINAL-3, 🐞 212) : ce que `glucose --…` sait faire, et rien
//! d'autre. Une option inconnue, ou un mot de trop, est refusée et ne fait rien : elle ouvrait une
//! fenêtre, et `--mettre-a-jour --help` posait la mise à jour.
//!
//! [`Geste`] est la seule liste : ce que [`lire`] reconnaît est ce que [`Geste::executer`] fait, le
//! compilateur y veille. Deux options n'y passent pas, `main` les prend avant tout le reste :
//! `--mcp` (sa sortie n'appartient qu'au protocole) et `--poser-le-paquet` (l'administrateur).

use crate::mise_a_jour::cycle;
use std::path::Path;

/// Un geste que la ligne de commande demande par une option, avec ce qu'il lui faut.
#[derive(Debug, PartialEq)]
pub enum Geste {
    /// `--version`.
    Version,
    /// `--mettre-a-jour` : cherche, prépare et pose, sans question ni relance.
    MettreAJour,
    /// `--sonder-moteur <nom>` : un moteur écarté survit-il ? (MOTEUR-1, fiche 84).
    SonderMoteur(String),
    /// `--envoyer-le-journal <fichier>` : la session qui vient de finir (JOURNAL-1, fiche 87).
    EnvoyerLeJournal(String),
}

/// **Le geste d'une ligne qui commence par `--`**, ou pourquoi on ne fait rien.
pub fn lire(mots: &[String]) -> Result<Geste, String> {
    let mots: Vec<&str> = mots.iter().map(String::as_str).collect();
    match mots.as_slice() {
        ["--version"] => Ok(Geste::Version),
        ["--mettre-a-jour"] => Ok(Geste::MettreAJour),
        ["--sonder-moteur", nom] => Ok(Geste::SonderMoteur((*nom).into())),
        ["--envoyer-le-journal", nom] => Ok(Geste::EnvoyerLeJournal((*nom).into())),
        _ => Err(format!(
            "« {} » n'est pas une option de Glucose ; glucose aide dit ce qu'il sait faire",
            mots.join(" ")
        )),
    }
}

impl Geste {
    /// **Le fait** ; rend le code de sortie. `dossier` est celui des réglages.
    pub fn executer(self, dossier: &Path) -> i32 {
        match self {
            Self::Version => {
                crate::dire!("Glucose {}", cycle::courante());
                0
            }
            Self::MettreAJour => cycle::poser_sans_fenetre(&dossier.join("mises-a-jour")),
            Self::SonderMoteur(nom) => crate::present::echelle::sonder(&nom),
            Self::EnvoyerLeJournal(nom) => {
                crate::telemetrie::envoyer_la_session(dossier.to_path_buf(), &nom)
            }
        }
    }
}
