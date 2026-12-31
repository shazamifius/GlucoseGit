//! **Ajouter un document dans de nouveaux onglets** (BOARDS-2).
//!
//! Un geste à part de `Ctrl+O`, qui reste « ouvrir » : on l'appelle du menu d'un onglet, ou
//! en lâchant un document sur la barre d'onglets. C'est le `Fichier › Ajouter` de Blender —
//! une copie dans le document courant, reliée à rien —, et ce que Figma fait d'un `.fig`
//! réimporté : son présent, sans son historique.
//!
//! Le noyau renomme tout et en fait **un** geste ([`glucose_core::store::Store::importer_un_document`]).
//! Ici, deux choses que le noyau ne peut pas savoir :
//!
//! * **ses images** se lisent dans leur document d'origine — une tranche vérifiée par son
//!   empreinte — jusqu'à ce que le scribe les copie dans celui-ci, au geste. Une clé déjà
//!   prise ici par d'autres octets est renommée d'après leur empreinte : deux images ne se
//!   confondent jamais, et une même image n'entre qu'une fois ;
//! * **ses cartes** se mesurent avant le geste, pour qu'il porte déjà leur hauteur, et sous leurs
//!   noms d'ici, pour que cette mesure soit la dernière (🐞 206).

use super::objets::Source;
use super::sujets::Contenu;
use crate::app::GlucoseApp;
use crate::error::{DesktopError, DesktopResult};
use glucose_core::compter::compte;
use glucose_core::miroir_disque::{images_par_tableau, reste_dehors, tableaux_du_disque};
use glucose_core::persist::histoire::{self, Ouvert};
use glucose_core::persist::tauri;
use glucose_core::store::Reponses;
use glucose_core::types::Project;
use std::collections::HashSet;
use std::io::Read;
use std::path::Path;

impl GlucoseApp {
    /// Le geste du menu : choisir un document, puis l'ajouter — par le sélecteur de fichiers au
    /// bureau ; au téléphone, qui n'en a pas, dans la liste des documents rangés (ACCES-1).
    pub(crate) fn choisir_un_document_a_ajouter(&mut self) {
        if self.ui.documents_ranges {
            self.montrer_les_documents_a_ajouter();
            return;
        }
        let demande = super::choix::Demande::AjouterUnDocument;
        let fichier = super::commands::un_document();
        self.demander_un_fichier(fichier, crate::dialogue::Mode::Un, demande);
    }

    /// **Ajoute ce document dans de nouveaux onglets**, en un geste, et le dit.
    pub(crate) fn ajouter_un_document(&mut self, chemin: &Path) {
        if super::canevas::est_un_canevas(chemin) {
            return self.importer_un_canevas(chemin);
        }
        let nom = chemin.file_stem().map_or_else(
            || "Document".to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        match lire_un_document_a_ajouter(chemin) {
            Ok(contenu) => self.faire_entrer(nom, contenu),
            Err(e) => self.dire_l_ajout(format!("« {nom} » n'a pas pu s'ajouter : {e}")),
        }
    }

    /// **Le pose dans des onglets neufs**, ses images placées ; `manquantes` : celles dont les octets
    /// ne sont pas sur cette machine.
    pub(super) fn poser_un_document(
        &mut self,
        (projet, manquantes): (Project, usize),
        nom: &str,
        reponses: &Reponses,
    ) {
        let renderer = &self.renderer;
        let entres = (self.store).importer_un_document(projet, nom, reponses, |tableaux| {
            crate::interactions::resize::ajuster_les_cartes(tableaux, renderer);
        });
        let message = match entres {
            Ok(onglets) => {
                let mut m = format!("« {nom} » ajouté — {}", compte(onglets.len(), "tableau"));
                if manquantes > 0 {
                    m.push_str(&format!(
                        ", {} sur cette machine",
                        compte(manquantes, "image introuvable")
                    ));
                }
                m + &format!(" — {} pour le retirer", self.dire_annuler())
            }
            Err(_) => super::sujets::pas_entre(nom),
        };
        self.dire_l_ajout(message);
    }

    fn dire_l_ajout(&mut self, message: String) {
        self.ui.show_toast(message);
        self.sonder();
    }

    /// **Chaque image se lira dans son document d'origine** jusqu'à ce que le scribe la copie
    /// ici. Une clé que ce document-ci donne déjà à d'autres octets est renommée.
    ///
    /// Une image que le document d'origine n'avait pas scellée garde sa clé : elle se lit
    /// comme là-bas, par son chemin. Une image qu'il avait scellée **vide** aussi : un objet
    /// vide n'est jamais une image (COLLER-2), et l'ouverture le savait déjà — l'ajout, lui,
    /// reprenait le vide (AJOUT-1).
    pub(super) fn placer_les_images(&self, projet: &mut Project, ouvert: &Ouvert, chemin: &Path) {
        let dehors: HashSet<String> = {
            let disque = tableaux_du_disque(projet);
            (images_par_tableau(projet))
                .filter(|(tableau, img)| reste_dehors(&disque, tableau, img))
                .map(|(_, img)| img.id.clone())
                .collect()
        };
        for img in projet.toutes_les_images_mut() {
            let Some(cle) = img.src.clone() else {
                continue;
            };
            let Some((empreinte, t)) = ouvert
                .liens
                .get(&cle)
                .and_then(|e| ouvert.objets.get(e).map(|t| (*e, *t)))
                .filter(|(_, t)| t.longueur > 0)
            else {
                continue;
            };
            // Un chemin n'est une clé que dans son dossier du disque.
            let neuve = || self.disque.objets.cle_sans_chemin(&cle, &empreinte);
            let cle = (!dehors.contains(&img.id))
                .then(neuve)
                .flatten()
                .unwrap_or(cle);
            let nom = ouvert.noms.retenu(&cle).map(str::to_string);
            let cle = match self.disque.objets.source(&cle) {
                None => cle,
                Some(
                    Source::Tranche { empreinte: e, .. } | Source::Ailleurs { empreinte: e, .. },
                ) if e == empreinte => {
                    continue;
                }
                Some(_) => {
                    let court = glucose_core::hash::hex_of(&empreinte);
                    format!("{cle}#{}", &court[..16])
                }
            };
            self.disque.objets.poser(
                &cle,
                Source::Ailleurs {
                    fichier: chemin.to_path_buf(),
                    empreinte,
                    offset: t.offset,
                    longueur: t.longueur,
                },
            );
            if let Some(nom) = nom {
                self.disque.objets.nommer(&cle, &nom);
            }
            img.src = Some(cle);
        }
    }
}

/// Lit le présent d'un document — de Glucose Rust ou de Glucose Tauri. Rien n'est placé encore : une
/// question peut attendre avant qu'il entre ([`super::sujets`]).
fn lire_un_document_a_ajouter(chemin: &Path) -> DesktopResult<Contenu> {
    let ouvrir_err = |e: std::io::Error| DesktopError::OpenFailed {
        path: chemin.display().to_string(),
        reason: e.to_string(),
    };
    let mut f = std::fs::File::open(chemin).map_err(ouvrir_err)?;
    let mut tete = [0u8; 16];
    let lus = f.read(&mut tete).map_err(ouvrir_err)?;
    let ou = chemin.to_path_buf();
    if tauri::reconnaitre(&tete[..lus]).is_some() {
        let octets = std::fs::read(chemin).map_err(ouvrir_err)?;
        let lu = tauri::lire(&octets).map_err(DesktopError::from)?;
        let (projet, _) = tauri::projet::traduire(&lu.0);
        return Ok(Contenu::Tauri(ou, lu, Box::new(projet)));
    }
    // Lu sans verrou d'écriture : un document qu'une autre fenêtre tient s'ajoute aussi,
    // et le document courant peut s'ajouter à lui-même.
    let f = std::fs::File::open(chemin).map_err(ouvrir_err)?;
    let ouvert = histoire::ouvrir(&mut std::io::BufReader::new(f))?;
    Ok(Contenu::Glucose(ou, Box::new(ouvert)))
}

#[cfg(test)]
mod tests;
