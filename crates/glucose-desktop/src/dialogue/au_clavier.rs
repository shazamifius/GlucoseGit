//! **Le chemin écrit à la main, là où aucun sélecteur ne répond** (decisions/23, étape 3).
//!
//! Sous Linux, le sélecteur de fichier est celui du portail du bureau (`xdg-desktop-portal`),
//! par notre client D-Bus. Un bureau sans portail — un gestionnaire de fenêtres nu, une session
//! sans bus — n'en a aucun ; `zenity`, puis `kdialog`, prennent alors la suite
//! ([`super::zenity_kdialog`]). Une machine qui n'a aucun des trois ne pourrait ni ouvrir, ni
//! enregistrer, ni importer (charte : aucune machine exclue). Glucose pose donc sa propre
//! question, un champ où écrire le chemin — sans rien demander au système qu'un fichier — et
//! nomme ce qui donnerait un vrai sélecteur.
//!
//! Le chemin se vérifie avant de partir : un fichier pour ouvrir, un dossier pour un dossier,
//! un dossier existant où enregistrer — et un fichier qui existe déjà ne s'écrase qu'à la
//! seconde validation, comme le sélecteur du portail le demande. Ce qui ne va pas se dit dans
//! la question, reposée avec ce qu'on avait écrit. Renoncer, c'est renoncer au sélecteur : la
//! demande le sait ([`GlucoseApp::suivre_le_choix`]).

use super::Mode;
use crate::app::GlucoseApp;
use crate::persist::choix::Demande;
use crate::ui::question::{Champ, Question, Reponse, Suite};
use glucose_core::text::Selection;
use std::path::{Path, PathBuf};

/// Ce que la question dit, et le bouton qui valide, pour chaque sélecteur.
fn mots(mode: Mode) -> (&'static str, &'static str) {
    match mode {
        Mode::Un => ("Ouvrir", "Ouvrir"),
        Mode::Plusieurs => ("Importer", "Importer"),
        Mode::Enregistrer => ("Enregistrer sous", "Enregistrer"),
        Mode::Dossier => ("Choisir un dossier", "Choisir"),
    }
}

/// **Le chemin que ce texte désigne, s'il convient à ce sélecteur** — ou ce qui ne va pas, en
/// une phrase. `~` est la maison ; un chemin relatif ne désigne rien de sûr : refusé.
pub(crate) fn chemin_ecrit(
    texte: &str,
    mode: Mode,
    maison: Option<&Path>,
) -> Result<PathBuf, String> {
    let texte = texte.trim();
    let chemin = match (texte.strip_prefix('~'), maison) {
        (Some(""), Some(m)) => m.to_path_buf(),
        (Some(reste), Some(m)) if reste.starts_with('/') => m.join(&reste[1..]),
        _ => PathBuf::from(texte),
    };
    if texte.is_empty() {
        return Err("Le chemin est vide.".to_string());
    }
    if !chemin.is_absolute() {
        return Err("Écrivez un chemin complet, qui commence par / ou par ~.".to_string());
    }
    let nom = chemin.display();
    match mode {
        Mode::Un | Mode::Plusieurs if !chemin.is_file() => {
            Err(format!("« {nom} » n'est pas un fichier."))
        }
        Mode::Dossier if !chemin.is_dir() => Err(format!("« {nom} » n'est pas un dossier.")),
        Mode::Enregistrer if chemin.is_dir() => Err(format!("« {nom} » est un dossier.")),
        Mode::Enregistrer if !chemin.parent().is_some_and(Path::is_dir) => {
            Err(format!("Le dossier de « {nom} » n'existe pas."))
        }
        _ => Ok(chemin),
    }
}

/// La maison de l'utilisateur, d'où partent les chemins.
fn maison() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|m| m.is_absolute())
}

/// **Ce que le champ propose d'abord** : la maison, et le nom proposé s'il y en a un.
pub(crate) fn propose(nom: Option<&str>) -> String {
    let mut texte = maison().map_or_else(|| "/".to_string(), |m| m.display().to_string());
    if !texte.ends_with('/') {
        texte.push('/');
    }
    texte.push_str(nom.unwrap_or(""));
    texte
}

/// **Ce qu'attend un chemin écrit** : la demande qu'il servira, le sélecteur qu'il remplace, et
/// le fichier existant qu'une seconde validation du même texte écrase.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attente {
    pub demande: Demande,
    pub mode: Mode,
    pub remplacer: Option<PathBuf>,
}

/// « Ce fichier existe déjà » — son seul nom : le champ montre déjà son chemin.
fn deja_la(chemin: &Path) -> String {
    let nom = chemin
        .file_name()
        .unwrap_or(chemin.as_os_str())
        .to_string_lossy();
    format!("« {nom} » existe déjà : « Remplacer » l'écrase.")
}

/// **Ce que la question dit** : ce qui n'allait pas, puis pourquoi on écrit un chemin — ou, si
/// elle ne vient que confirmer un fichier à écraser (🐞 163), cela seul.
fn texte_de(mode: Mode, ennui: Option<String>, remplacer: Option<&Path>) -> String {
    match (ennui, remplacer) {
        (None, Some(r)) => deja_la(r),
        (ennui, _) => {
            let mut texte = ennui.map(|e| e + "\n\n").unwrap_or_default();
            texte.push_str(
                "Aucun sélecteur de fichier ne répond sur ce bureau (ni le portail du \
                 bureau, ni zenity, ni kdialog). Pour un vrai sélecteur, installez \
                 xdg-desktop-portal-gtk. ",
            );
            if mode == Mode::Plusieurs {
                texte.push_str("Un seul fichier à la fois, ici. ");
            }
            texte.push_str("Écrivez son chemin complet :");
            texte
        }
    }
}

impl GlucoseApp {
    /// **Demande le chemin à écrire**, `ecrit` dans le champ ; `ennui`, ce qui n'allait pas la
    /// fois d'avant ; `remplacer`, le fichier qu'une nouvelle validation du même texte écrase.
    #[cfg_attr(
        not(any(test, all(unix, not(any(target_os = "macos", target_os = "android"))))),
        allow(dead_code)
    )]
    pub(crate) fn demander_un_chemin(
        &mut self,
        (demande, mode): (Demande, Mode),
        ecrit: String,
        (ennui, remplacer): (Option<String>, Option<PathBuf>),
    ) {
        let (titre, bouton) = mots(mode);
        let texte = texte_de(mode, ennui, remplacer.as_deref());
        let bouton = if remplacer.is_some() {
            "Remplacer"
        } else {
            bouton
        };
        let question = Question {
            titre: titre.to_string(),
            texte,
            champ: Some(Champ {
                selection: Selection::at(ecrit.len()),
                texte: ecrit,
            }),
            choix: vec![
                (bouton.to_string(), Reponse::Oui),
                ("Annuler".to_string(), Reponse::Annuler),
            ],
            ..Default::default()
        };
        let suite = Suite::Chemin(Attente {
            demande,
            mode,
            remplacer,
        });
        self.demander(question, suite);
    }

    /// **La réponse** : un chemin qui convient part comme un choix du sélecteur ; sinon la
    /// question revient, avec ce qui ne va pas. Renoncer rend « rien », comme le sélecteur.
    pub(crate) fn repondre_au_chemin(
        &mut self,
        Attente {
            demande,
            mode,
            remplacer,
        }: Attente,
        reponse: Reponse,
        champ: Option<String>,
    ) {
        let (Reponse::Oui, Some(ecrit)) = (reponse, champ) else {
            self.suivre_le_choix(demande, None);
            return;
        };
        // Le nom tapé qui existe se confirme ici, comme le portail le fait ; celui que la demande
        // changerait (« essai » → « essai.glucose ») se confirme dans `suivre_le_choix`, pour
        // les deux voies à la fois (🐞 163).
        match chemin_ecrit(&ecrit, mode, maison().as_deref()) {
            Ok(chemin)
                if mode == Mode::Enregistrer
                    && chemin.exists()
                    && Some(&chemin) != remplacer.as_ref() =>
            {
                let ennui = deja_la(&chemin);
                self.demander_un_chemin((demande, mode), ecrit, (Some(ennui), Some(chemin)));
            }
            Ok(chemin) => self.suivre_le_choix(demande, Some(vec![chemin])),
            Err(ennui) => self.demander_un_chemin((demande, mode), ecrit, (Some(ennui), None)),
        }
    }
}

#[cfg(test)]
#[path = "au_clavier/tests.rs"]
mod tests;
