//! **Une frappe en attente qui ne se lit pas** (🐞 454) : le disque refuse de la rendre, ou ce qu'il rend est abîmé.
//!
//! Elle passait pour absente : ses mots ne revenaient pas, sans un mot, et la première touche tapée ensuite écrivait
//! par-dessus. Seule une frappe **absente** vaut rien ; toute autre se met de côté, et se dit.

use crate::persist::recuperation;
use glucose_core::persist::histoire::{saisie, Chaine, Saisie};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Pourquoi elle ne se lit pas, et où elle est gardée — `None` : elle n'a pas pu être mise de côté.
#[derive(Debug)]
pub struct Illisible {
    raison: String,
    garde: Option<PathBuf>,
}

impl Illisible {
    /// Un membre de phrase : l'ouverture l'ajoute au sien.
    pub(crate) fn dire(&self, au_telephone: bool) -> String {
        let ou = match &self.garde {
            Some(garde) => format!("il est gardé{}", recuperation::dans(garde, au_telephone)),
            None => "et il n'a pas pu être mis de côté".to_string(),
        };
        format!(
            "un texte que tu tapais ne se relit plus ({}) : {ou}",
            self.raison
        )
    }
}

/// **Relit cette frappe** : le geste qu'elle suivait et ce qu'elle porte, rien si elle est absente.
pub(crate) fn relire(
    fichier: &Path,
    brouillons: &Path,
) -> Result<Option<(Chaine, Saisie)>, Illisible> {
    let raison = match std::fs::read(fichier) {
        Ok(octets) => match saisie::lire(&octets) {
            Some(lue) => return Ok(Some(lue)),
            None => "son fichier est abîmé".to_string(),
        },
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => e.to_string(),
    };
    let garde = recuperation::ranger(fichier, brouillons).ok();
    Err(Illisible { raison, garde })
}
