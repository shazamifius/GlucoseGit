//! **Où commence l'écriture** : ce que le scribe reçoit pour reprendre un fichier, ou en
//! commencer un neuf.

use glucose_core::persist::histoire::{ouvrir::Tranche, Chaine};
use std::collections::HashMap;
use std::path::PathBuf;

/// Où commence l'écriture.
pub struct Depart {
    pub chemin: PathBuf,
    /// La base à écrire d'abord, si le fichier n'existe pas encore.
    pub base: Option<Vec<u8>>,
    /// Où s'écrit la prochaine entrée, et la chaîne à y reprendre.
    pub fin: u64,
    pub chaine: Chaine,
    /// La version lue dans l'en-tête : une base v2 passe à 3 avant sa première entrée.
    pub version: u16,
    /// Le schéma que l'en-tête dit déjà (🐞 97) : 0 avant la v4.
    pub schema_dit: u16,
    /// Les octets déjà dans le fichier, par empreinte.
    pub objets: HashMap<[u8; 32], Tranche>,
    /// La chaîne après le dernier geste : là où une saisie s'accroche.
    pub dernier_geste: Chaine,
    /// Le dossier où vivent les saisies : celui des brouillons.
    pub saisies: PathBuf,
    /// Octets de gestes écrits depuis le dernier instantané, et taille de celui-ci.
    pub depuis: u64,
    pub taille: u64,
    /// Les en-têtes abîmés retrouvés entiers, à récrire avant toute écriture (fiche 330).
    pub en_tetes: Vec<glucose_core::persist::histoire::EnTeteRefait>,
    /// Les réparer à l'ouverture, sans demander (fiche 334) ; sinon ils attendent sa réponse.
    pub reparer_seul: bool,
}

impl Depart {
    /// Un fichier neuf, qui commencera par cette base.
    /// `taille` : celle de son document, l'instantané que la base porte.
    pub fn neuf(
        chemin: PathBuf,
        base: Vec<u8>,
        saisies: PathBuf,
        taille: u64,
    ) -> Result<Self, String> {
        let chaine = Chaine::de_la_base(&base).map_err(|e| e.to_string())?;
        Ok(Self {
            chemin,
            fin: base.len() as u64,
            chaine,
            version: glucose_core::persist::container::CONTAINER_VERSION,
            schema_dit: 0,
            objets: HashMap::new(),
            base: Some(base),
            dernier_geste: chaine,
            saisies,
            depuis: 0,
            taille,
            en_tetes: Vec::new(),
            reparer_seul: true,
        })
    }
}
