//! **Des fichiers glissés de l'explorateur de VS Code** : ils n'arrivent pas en `text/uri-list`, mais par une adresse
//! `file://` dans `text/x-moz-url` — la première seulement —, et par la liste entière dans les données que Chromium
//! garde pour lui.
//!
//! # Une page web ne doit pas ouvrir un fichier du disque
//!
//! Une page écrit ce qu'elle veut dans un glisser, un chemin compris : lâchée ici, elle ferait entrer dans un document
//! un fichier que personne n'a désigné. Ce qui prouve que la source n'est pas une page :
//!
//! * **Chromium** remplace par `about:blank#blocked` toute adresse `file://` qu'une page met dans un glisser ;
//! * **Firefox** la laisse passer, mais ajoute toujours [`MARQUE_DE_FIREFOX`] à côté : le navigateur l'écrit, la page ne
//!   peut pas l'enlever.
//!
//! Une adresse `file://` sans cette marque vient donc d'un programme de cet appareil, et seulement alors sa liste se
//! croit. Un onglet de VS Code n'a que la liste, sans cette preuve : il ne se prend pas, et Glucose dit comment faire.

use super::{lire_la_liste, texte_de, LIEN_DE_FIREFOX};
use crate::agents::json::Json;
use crate::plateforme::chromium::{self, donnee_de, LISTE_DE_VSCODE};
use std::path::PathBuf;

/// Ce que Firefox offre avec toute adresse glissée d'une page.
const MARQUE_DE_FIREFOX: &str = "_NETSCAPE_URL";
/// Les types qu'une page, ou VS Code, invente : Chromium les range ensemble sous celui-ci.
pub(super) const DONNEES_DE_CHROMIUM: &str = "chromium/x-web-custom-data";

/// **Les fichiers qu'un éditeur de cet appareil offre** ; aucun, si rien ne prouve que ce n'est pas une page.
pub(super) fn fichiers(
    offerts: &[String],
    lire: &mut impl FnMut(&str) -> Option<Vec<u8>>,
) -> Vec<PathBuf> {
    let offert = |t: &str| offerts.iter().any(|o| o == t);
    if offert(MARQUE_DE_FIREFOX) || !offert(LIEN_DE_FIREFOX) {
        return Vec::new();
    }
    let lien = lire(LIEN_DE_FIREFOX).map(|o| texte_de(&o));
    let mut chemins = lien.map_or_else(Vec::new, |l| un_fichier(&l));
    if chemins.is_empty() || !offert(DONNEES_DE_CHROMIUM) {
        return chemins;
    }
    let donnees = lire(DONNEES_DE_CHROMIUM).unwrap_or_default();
    let liste = donnee_de(&donnees, LISTE_DE_VSCODE).and_then(|t| Json::lire(&t).ok());
    let adresses = liste.as_ref().and_then(Json::as_liste).unwrap_or_default();
    for chemin in adresses
        .iter()
        .filter_map(Json::as_str)
        .flat_map(un_fichier)
    {
        if !chemins.contains(&chemin) {
            chemins.push(chemin);
        }
    }
    chemins
}

/// **Ce qu'il faut dire d'un glisser qui n'offre que des données de Chromium** : elles seules ne prouvent rien. Une page
/// qui se ferait passer pour VS Code n'y gagne que cette phrase.
pub(super) fn refus(
    offerts: &[String],
    lire: &mut impl FnMut(&str) -> Option<Vec<u8>>,
) -> Option<&'static str> {
    if offerts.iter().any(|o| o != DONNEES_DE_CHROMIUM) || offerts.is_empty() {
        return None;
    }
    let donnees = lire(DONNEES_DE_CHROMIUM).unwrap_or_default();
    Some(chromium::refus(&donnees))
}

/// Le fichier de la première ligne ; ce qui suit un `#` dit un endroit dedans (un `#` du nom s'écrit `%23`).
fn un_fichier(adresse: &str) -> Vec<PathBuf> {
    let ligne = adresse.lines().next().unwrap_or_default();
    lire_la_liste(ligne.split('#').next().unwrap_or_default()).0
}

#[cfg(test)]
mod tests;
