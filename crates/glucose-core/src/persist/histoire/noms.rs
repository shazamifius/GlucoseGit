//! **Le nom d'une photo, à côté de son lien** (fiche 329) : sa clé ne le dit plus, et cette entrée ne quitte pas le fichier.
//!
//! Facultative (PERSIST-5) : une version d'avant l'enjambe, montre la photo sous le nom « image.jpg », et recopie l'entrée
//! quand elle allège. Une entrée par clé ; la dernière vaut. Un instantané ne les porte pas : elles se relisent où qu'elles soient.

use super::super::bytes::{Reader, Writer};
use crate::error::CoreResult;

/// Le contenu d'une entrée : la clé, puis son nom.
pub fn contenu_nom(cle: &str, nom: &str) -> Vec<u8> {
    let mut w = Writer::new();
    w.text(cle);
    w.text(nom);
    w.into_bytes()
}

pub(super) fn lire(r: &mut Reader<'_>) -> CoreResult<(String, String)> {
    Ok((r.text()?, r.text()?))
}
