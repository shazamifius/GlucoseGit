//! **Ce qu'une photo dit de plus que son image ne sort pas** (🐞 323) : ni vers un canevas partagé, ni dans un export. Un seul
//! réglage pour les deux ; le document, lui, garde toujours la photo entière.

use super::choix_retenu::{choisi, retenir_le_choix};
use glucose_core::discretion;
use std::path::Path;

/// Le fichier du réglage : sa présence veut dire « avec tout ».
const RETENU: &str = "photos-entieres";

/// A-t-il choisi de tout laisser sortir ?
pub fn entieres(reglages: &Path) -> bool {
    choisi(reglages, RETENU)
}

pub fn retenir(reglages: &Path, entieres: bool) -> std::io::Result<()> {
    retenir_le_choix(reglages, RETENU, entieres)
}

/// Les octets qui sortent. Un format qu'on ne sait pas lire sort tel quel, et la fenêtre le dit. `None` : elle est abîmée au
/// point qu'on ne sait pas ce qu'elle dit, et elle ne sort pas.
pub fn ce_qui_sort(octets: Vec<u8>, entiere: bool) -> Option<Vec<u8>> {
    match entiere {
        true => Some(octets),
        false => Some(discretion::alleger(&octets).unwrap_or(octets)).filter(|o| !o.is_empty()),
    }
}
