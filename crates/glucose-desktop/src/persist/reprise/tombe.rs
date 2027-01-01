//! **Un document qui fait tomber Glucose ne le refait pas à chaque lancement** (🐞 590).
//!
//! Le lancement rouvre le dernier document. S'il fait tomber Glucose — la mémoire du téléphone pleine, une faute au dessin —, le
//! suivant le rouvrait et tombait de même, sans jamais arriver à l'écran ni rien dire.
//!
//! # Observer, sans deviner la cause
//!
//! Comme l'échelle des moteurs (MOTEUR-1) : avant d'ouvrir un document, Glucose écrit son chemin ; il l'efface quand il l'a montré
//! en entier, photos comprises, ou quand on quitte Glucose. **Un chemin encore écrit au lancement suivant dit que ce document
//! n'est pas arrivé à l'écran.** Il ne se rouvre pas seul : Glucose le dit, et le rouvrir est un geste.
//!
//! Un arrêt qui n'y est pour rien (une coupure de courant à cet instant) coûte donc un geste, jamais un document.
//!
//! Chacun garde sa ligne tant qu'il ne s'est pas rouvert : « Plus tard » n'est pas oublier.
//!
//! Deux fils lisent des documents à côté, sans qu'on les demande : le recensement des domaines, dès le lancement, et les vignettes
//! de la liste. Ils laissent celui-là ([`attend`]) : le relire ferait tomber Glucose de même.

use super::Interrompu;
use crate::app::GlucoseApp;
use crate::persist::close::Ensuite;
use crate::ui::question::{Question, Reponse, Suite};
use std::path::{Path, PathBuf};

/// Le fichier de ce qui s'ouvrait quand Glucose s'est arrêté, dans le dossier de Glucose.
const EN_OUVERTURE: &str = "en-ouverture.txt";

/// Ceux que ce fichier nomme, et qui existent encore.
fn lire(fichier: &Path) -> Vec<PathBuf> {
    let texte = std::fs::read_to_string(fichier).unwrap_or_default();
    let lignes = texte.lines().map(PathBuf::from);
    lignes.filter(|p| p.is_file()).collect()
}

/// **Ce document attend-il qu'on le demande ?** Personne d'autre ne le lit d'ici là.
pub(crate) fn attend(glucose: &Path, document: &Path) -> bool {
    lire(&glucose.join(EN_OUVERTURE))
        .iter()
        .any(|t| t == document)
}

/// Où s'écrit ce qui s'ouvre, et ce qui s'ouvre en ce moment. Sans fichier (une épreuve, un banc), rien ne s'écrit.
#[derive(Debug, Default)]
pub struct Tombes {
    fichier: Option<PathBuf>,
    en_ouverture: Option<PathBuf>,
}

impl Tombes {
    /// Ceux qui ne sont pas arrivés à l'écran, et qui existent encore.
    pub(super) fn lire(&self) -> Vec<PathBuf> {
        self.fichier.as_deref().map(lire).unwrap_or_default()
    }

    /// Un témoin qui ne s'écrit pas ne retient rien : Glucose ouvre comme avant.
    fn ecrire(&self, tombes: &[PathBuf]) {
        let Some(fichier) = &self.fichier else {
            return;
        };
        if let Some(dossier) = fichier.parent() {
            let _ = std::fs::create_dir_all(dossier);
        }
        let texte: String = tombes
            .iter()
            .map(|p| format!("{}\n", p.display()))
            .collect();
        let _ = crate::persist::atomic::write_atomic(fichier, texte.as_bytes());
    }

    /// **Celui-ci va s'ouvrir.** Celui d'avant, s'il n'avait pas fini, laisse sa place sans être tombé.
    pub(crate) fn j_ouvre(&mut self, chemin: &Path) {
        self.il_tient();
        if self.fichier.is_none() {
            return;
        }
        let mut tombes = self.lire();
        if !tombes.iter().any(|t| t == chemin) {
            tombes.push(chemin.to_path_buf());
        }
        self.ecrire(&tombes);
        self.en_ouverture = Some(chemin.to_path_buf());
    }

    /// En ouvre-t-on un ? Lu à chaque image.
    pub(crate) fn s_ouvre(&self) -> bool {
        self.en_ouverture.is_some()
    }

    /// **Il n'a pas fait tomber Glucose** : il est à l'écran, il s'est refusé, ou l'on est parti.
    pub(crate) fn il_tient(&mut self) {
        if let Some(chemin) = self.en_ouverture.take() {
            let mut tombes = self.lire();
            tombes.retain(|t| *t != chemin);
            self.ecrire(&tombes);
        }
    }
}

impl GlucoseApp {
    /// Au vrai lancement, avant d'ouvrir quoi que ce soit.
    pub(crate) fn guetter_les_chutes(&mut self) {
        let glucose = self.disque.brouillons.parent();
        self.lancement.tombes.fichier = glucose.map(|d| d.join(EN_OUVERTURE));
    }

    /// **Ce qui se rouvrirait, sauf s'il a fait tomber Glucose** : il est alors rendu à part.
    pub(super) fn sans_le_tombe(
        &self,
        premier: Option<Interrompu>,
    ) -> (Option<Interrompu>, Option<PathBuf>) {
        let Some(Interrompu::Document(chemin) | Interrompu::Brouillon(chemin)) = &premier else {
            return (premier, None);
        };
        match self.lancement.tombes.lire().contains(chemin) {
            true => (None, Some(chemin.clone())),
            false => (premier, None),
        }
    }

    /// Dit pourquoi il n'est pas là, et le rouvre d'un geste.
    pub(super) fn dire_le_tombe(&mut self, chemin: PathBuf) {
        let quoi = match self.est_un_brouillon(&chemin) {
            true => "ton travail sans nom".to_string(),
            false => format!("« {} »", super::super::documents::nom_de(&chemin)),
        };
        let question = Question {
            titre: "Un document n'est pas rouvert".into(),
            texte: format!(
                "La dernière fois, Glucose s'est arrêté pendant qu'il ouvrait {quoi}. Il est toujours là.\n\nPour que \
                 Glucose puisse s'ouvrir, il attend que tu le demandes."
            ),
            choix: vec![
                ("Le rouvrir".into(), Reponse::Oui),
                ("Plus tard".into(), Reponse::Annuler),
            ],
            ..Default::default()
        };
        self.demander(question, Suite::Rouvrir(chemin));
    }

    fn est_un_brouillon(&self, chemin: &Path) -> bool {
        chemin.starts_with(&self.disque.brouillons)
    }

    /// **Le document qu'une question proposait d'ouvrir** : un reçu d'une autre application, ou un tombé. Sans un oui, il attend.
    pub(crate) fn ouvrir_le_propose(&mut self, suite: Suite, oui: bool) {
        match suite {
            Suite::OuvrirLeRecu(recu) if oui => self.laisser_puis(Ensuite::Ouvrir(recu)),
            Suite::Rouvrir(chemin) if oui => self.rouvrir_le_tombe(chemin),
            _ => {}
        }
    }

    fn rouvrir_le_tombe(&mut self, chemin: PathBuf) {
        match self.est_un_brouillon(&chemin) {
            true => self.reprendre_un_brouillon_libere(&chemin),
            false => self.laisser_puis(Ensuite::Ouvrir(chemin)),
        }
    }
}

#[cfg(test)]
mod tests;
