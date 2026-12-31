//! **Ouvrir un document de Glucose Tauri** : le lire, le traduire, montrer ses images tout de
//! suite, et les sceller dans le premier fichier qu'il aura.
//!
//! Le document importé n'a **pas de nom** : il n'est pas encore un document de Glucose Rust.
//! Son fichier Tauri n'est jamais réécrit — Glucose Tauri doit pouvoir le rouvrir tel qu'il
//! l'a laissé. `Ctrl+S` demande où l'enregistrer ; le premier geste ouvre un brouillon.
//!
//! Les images restent d'abord **là où Tauri les rangeait** — son magasin, ou le dossier
//! `objects/` d'un document portable — et s'affichent depuis là. Le scribe les copie dans le
//! fichier de Glucose Rust dès qu'il existe (voir [`super::ecriture`]).

use super::objets::Source;
use crate::app::GlucoseApp;
use crate::error::{DesktopError, DesktopResult};
use glucose_core::compter::compte;
use glucose_core::persist::tauri::{self, projet::Provenance};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Ce qu'un import a trouvé, et ce qu'il n'a pas pu garder.
#[derive(Debug, Default, PartialEq)]
pub struct Importe {
    pub nb_images: usize,
    pub nb_annotations: usize,
    /// Combien, parmi elles, sont des flèches.
    pub nb_fleches: usize,
    /// Images dont les octets sont introuvables sur cette machine.
    pub manquantes: usize,
    /// Ce que le modèle de Glucose Rust ne porte pas encore.
    pub omis: Vec<(&'static str, usize)>,
    /// Octets de fin ignorés : un enregistrement de Tauri interrompu.
    pub fin_ignoree: usize,
}

impl GlucoseApp {
    /// Importe le document Tauri `octets`, lu depuis `chemin`.
    pub(crate) fn importer_de_tauri(
        &mut self,
        chemin: &Path,
        octets: &[u8],
    ) -> DesktopResult<Importe> {
        let lu = tauri::lire(octets).map_err(DesktopError::from)?;
        self.quitter_le_document();
        let (projet, importe) = self.placer_un_document_tauri(chemin, lu);
        // Ses images portées en base64 attendent le premier fichier pour s'y sceller.
        for cle in projet.toutes_les_images().filter_map(|i| i.src.clone()) {
            if let Some(Source::Memoire(octets)) = self.disque.objets.source(&cle) {
                self.disque.a_sceller.push((cle, octets));
            }
        }
        self.adopter_un_import(projet);
        Ok(importe)
    }

    /// **Traduit un document Tauri déjà lu, et place ses images dans le registre** : ce que
    /// l'ouverture et l'ajout dans un onglet partagent (BOARDS-2). Rien du document courant
    /// n'est touché ici.
    pub(crate) fn placer_un_document_tauri(
        &mut self,
        chemin: &Path,
        (valeur, fin_ignoree): (tauri::Valeur, usize),
    ) -> (glucose_core::types::Project, Importe) {
        let (mut projet, rapport) = tauri::projet::traduire(&valeur);
        let dossier = chemin.parent();
        let magasin = crate::tauri::magasin_tauri();
        let provenances: HashMap<&str, &Provenance> = rapport
            .provenances
            .iter()
            .map(|(id, p)| (id.as_str(), p))
            .collect();
        let mut importe = Importe {
            fin_ignoree,
            omis: rapport.omis.iter().map(|(k, v)| (*k, *v)).collect(),
            ..Importe::default()
        };
        importe.nb_annotations = projet.nombre_d_annotations();
        importe.nb_fleches = projet.nombre_de_fleches();
        for img in projet.toutes_les_images_mut() {
            importe.nb_images += 1;
            let prov = provenances.get(img.id.as_str()).copied();
            let cle = self.placer(&img.id, prov, dossier, magasin.as_deref());
            let ici = |c: &String| self.disque.objets.source(c).is_some();
            importe.manquantes += usize::from(!cle.as_ref().is_some_and(ici));
            img.src = cle;
        }
        (projet, importe)
    }

    /// La clé d'une image importée, et d'où ses octets se liront en attendant d'être scellés.
    fn placer(
        &mut self,
        id: &str,
        provenance: Option<&Provenance>,
        dossier: Option<&Path>,
        magasin: Option<&Path>,
    ) -> Option<String> {
        match provenance? {
            Provenance::Octets(octets) => {
                let cle = format!("tauri:{id}");
                self.disque
                    .objets
                    .poser(&cle, Source::Memoire(Arc::new(octets.clone())));
                Some(cle)
            }
            p => {
                if let Some(chemin) = crate::tauri::localiser(p, dossier, magasin) {
                    return Some(
                        self.disque
                            .objets
                            .poser_un_fichier(&chemin.to_string_lossy()),
                    );
                }
                // Le fichier que le document nomme : l'image le garde, et se retrouve à la main.
                match p {
                    Provenance::Chemin(c) => Some(c.clone()),
                    _ => None,
                }
            }
        }
    }

    /// Fait du projet importé le document courant, sans fichier.
    pub(super) fn adopter_un_import(&mut self, projet: glucose_core::types::Project) {
        self.adopter_le_projet(projet, super::adopter::Memoire::default());
        self.disque.depart = Some(self.store.project.clone());
        self.project_path = None;
        // Un document importé n'est pas encore enregistré en Glucose Rust : il est « modifié »,
        // et fermer sans l'enregistrer posera la question.
        self.saved_version = self.store.version.wrapping_sub(1);
        self.suivre_le_document();
    }
}

/// Le toast d'un import : ce qui est venu, ce qui manque, ce qui n'a pas pu venir.
pub fn message_d_import(nom: &str, i: &Importe, enregistrer: &str) -> String {
    let mut msg = format!(
        "« {nom} » importé de Glucose Tauri — {}",
        super::canevas::ce_qui_est_venu(i.nb_annotations - i.nb_fleches, i.nb_fleches, i.nb_images)
    );
    if i.manquantes > 0 {
        msg.push_str(&format!(
            ", {} sur cette machine",
            compte(i.manquantes, "image introuvable")
        ));
    }
    for (quoi, n) in &i.omis {
        msg.push_str(&format!(", {n} × {quoi} non repris"));
    }
    if i.fin_ignoree > 0 {
        msg.push_str(", la fin d'un enregistrement interrompu ignorée");
    }
    msg.push_str(&format!(
        " — {enregistrer} pour l'enregistrer en Glucose Rust"
    ));
    msg
}
