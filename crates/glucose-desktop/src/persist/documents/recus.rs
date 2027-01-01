//! **Un document reçu d'une autre application, au téléphone.** Partagé depuis un courriel, une messagerie ou Fichiers, un
//! `.glucose` n'est pas un élément à poser sur le canevas : il rejoint les documents de Glucose, puis Glucose propose de
//! l'ouvrir. Rangé d'abord, demandé ensuite : une question fermée par mégarde ne le perd pas.

use super::gestion::nom_valide;
use super::nom_de;
use crate::app::GlucoseApp;
use crate::persist::atomic::renommer_sans_ecraser;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::persist::FILE_EXTENSION;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Ce nom est-il celui d'un document de Glucose ?
pub(crate) fn est_un_glucose(nom: &Path) -> bool {
    nom.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(FILE_EXTENSION))
}

/// **Range ce fichier reçu parmi les documents**, sous son nom, ou « X 2 », « X 3 »… s'il est pris. Le fichier se déplace,
/// entier, d'un seul geste : aucun autre n'est écrasé, et rien ne se copie.
fn ranger(recu: &Path, dossier: &Path) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dossier)?;
    let nom = nom_valide(&nom_de(recu)).unwrap_or_else(|_| crate::persist::UNTITLED.to_string());
    let mut rang = 1u32;
    loop {
        let place = dossier.join(match rang {
            1 => format!("{nom}.{FILE_EXTENSION}"),
            n => format!("{nom} {n}.{FILE_EXTENSION}"),
        });
        match renommer_sans_ecraser(recu, &place) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => rang += 1,
            fait => return fait.map(|()| place),
        }
    }
}

impl GlucoseApp {
    /// **Les documents de ce lot se rangent**, et le reste est rendu, à poser. Au bureau, qui a un sélecteur et des dossiers, le
    /// lot est rendu tel quel.
    pub(crate) fn ranger_les_documents_recus(&mut self, chemins: &[PathBuf]) -> Vec<PathBuf> {
        let (documents, reste): (Vec<PathBuf>, Vec<PathBuf>) =
            (chemins.iter().cloned()).partition(|c| self.ui.documents_ranges && est_un_glucose(c));
        let mut ranges = Vec::new();
        for recu in &documents {
            match ranger(recu, &self.disque.documents) {
                Ok(place) => {
                    self.disque.recus.insert(place.clone());
                    ranges.push(place);
                }
                Err(e) => {
                    let dit = format!("« {} » n'a pas pu se ranger : {e}", nom_de(recu));
                    self.ui.show_alerte(dit);
                }
            }
        }
        self.annoncer_les_documents_recus(&ranges);
        reste
    }

    /// Un seul : l'ouvrir ? Plusieurs : la liste des documents, où ils sont en tête. Une question déjà posée garde l'écran.
    fn annoncer_les_documents_recus(&mut self, ranges: &[PathBuf]) {
        let dit = match ranges {
            [] => return,
            [un] => format!("« {} » est rangé dans tes documents.", nom_de(un)),
            plusieurs => format!("{} documents reçus, rangés ici.", plusieurs.len()),
        };
        match ranges {
            _ if self.ui.question.is_some() => self.ui.ajouter_au_toast(dit),
            [un] => {
                let question = Question {
                    titre: "Un document est arrivé".into(),
                    texte: dit,
                    choix: vec![
                        ("L'ouvrir".into(), Reponse::Oui),
                        ("Plus tard".into(), Reponse::Annuler),
                    ],
                    ..Default::default()
                };
                self.demander(question, Suite::OuvrirLeRecu(un.clone()));
            }
            _ => self.montrer_les_documents(Some(dit)),
        }
        self.sonder();
    }
}

#[cfg(test)]
#[path = "recus_tests.rs"]
mod tests;
