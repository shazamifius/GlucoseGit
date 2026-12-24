//! **Les gestes sans fenêtre** (TERMINAL-3, 🐞 212) : ce que `glucose --…` sait faire, et rien
//! d'autre. Une option inconnue, ou un mot de trop, est refusée et ne fait rien : elle ouvrait une
//! fenêtre, et `--mettre-a-jour --help` posait la mise à jour.
//!
//! [`Geste`] est la seule liste : ce que [`lire`] reconnaît est ce que [`Geste::executer`] fait, le
//! compilateur y veille. Deux options n'y passent pas, `main` les prend avant tout le reste :
//! `--mcp` (sa sortie n'appartient qu'au protocole) et `--poser-le-paquet` (l'administrateur).

use crate::mise_a_jour::cycle;
use crate::persist::reprise::seconde;
use std::path::{Path, PathBuf};

/// Un geste que la ligne de commande demande par une option, avec ce qu'il lui faut.
#[derive(Debug, PartialEq)]
pub enum Geste {
    /// `--version`.
    Version,
    /// `--politique` : ce que l'administrateur de ce poste a coupé.
    Politique,
    /// `--mettre-a-jour` : cherche, prépare et pose, sans question ni relance.
    MettreAJour,
    /// `--miniature <document> <image> <côté>` : l'image que l'explorateur de fichiers montre.
    Miniature(PathBuf, PathBuf, u32),
    /// `--sonder-moteur <nom>` : un moteur écarté survit-il ?
    SonderMoteur(String),
    /// `--envoyer-le-journal <fichier>` : la session qui vient de finir.
    EnvoyerLeJournal(String),
    /// `--rendre-la-main [document]` : faut-il ouvrir une fenêtre ?
    RendreLaMain(Option<PathBuf>),
    /// `--attendre-son-tour [document]` : attend qu'il faille en ouvrir une.
    AttendreSonTour(Option<PathBuf>),
}

/// Le document qui peut suivre une option ; un mot en forme d'option n'en est pas un.
fn document(suite: &[&str]) -> Option<Option<PathBuf>> {
    match suite {
        [] => Some(None),
        [d] if !d.starts_with('-') => Some(Some(d.into())),
        _ => None,
    }
}

/// **Le geste d'une ligne qui commence par `--`**, ou pourquoi on ne fait rien.
pub fn lire(mots: &[String]) -> Result<Geste, String> {
    let mots: Vec<&str> = mots.iter().map(String::as_str).collect();
    let geste = match mots.as_slice() {
        ["--version"] => Some(Geste::Version),
        ["--politique"] => Some(Geste::Politique),
        ["--mettre-a-jour"] => Some(Geste::MettreAJour),
        ["--miniature", document, image, cote] => {
            (cote.parse().ok()).map(|cote| Geste::Miniature(document.into(), image.into(), cote))
        }
        ["--sonder-moteur", nom] => Some(Geste::SonderMoteur((*nom).into())),
        ["--envoyer-le-journal", nom] => Some(Geste::EnvoyerLeJournal((*nom).into())),
        ["--rendre-la-main", suite @ ..] => document(suite).map(Geste::RendreLaMain),
        ["--attendre-son-tour", suite @ ..] => document(suite).map(Geste::AttendreSonTour),
        _ => None,
    };
    geste.ok_or_else(|| {
        format!(
            "« {} » n'est pas une option de Glucose ; glucose aide dit ce qu'il sait faire",
            mots.join(" ")
        )
    })
}

impl Geste {
    /// **Le fait** ; rend le code de sortie. `dossier` est celui des réglages.
    pub fn executer(self, dossier: &Path) -> i32 {
        // Une mise à jour ou un journal passent par le même mandataire que la fenêtre (fiche 530 § 5).
        #[cfg(target_os = "linux")]
        crate::plateforme::certificats::au_lancement(dossier);
        match self {
            Self::Version => {
                crate::dire!("{}", crate::mise_a_jour::origine::pour_un_terminal());
                0
            }
            Self::Politique => {
                let politique = crate::plateforme::politique::du_poste();
                crate::dire!("{}", politique.compte_rendu().trim_end());
                0
            }
            Self::MettreAJour => cycle::poser_sans_fenetre(&dossier.join("mises-a-jour")),
            Self::Miniature(document, image, cote) => {
                crate::persist::miniature::executer(&document, &image, cote)
            }
            Self::SonderMoteur(nom) => crate::present::echelle::sonder(&nom),
            Self::EnvoyerLeJournal(nom) => {
                crate::telemetrie::envoyer_la_session(dossier.to_path_buf(), &nom)
            }
            Self::RendreLaMain(demande) => seconde::rendre_la_main(dossier, demande),
            Self::AttendreSonTour(demande) => {
                seconde::attendre_son_tour(dossier, demande.as_deref());
                0
            }
        }
    }
}
