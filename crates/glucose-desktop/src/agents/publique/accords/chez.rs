//! **Où travaille une IA branchée sur une seule membrane** (fiches 554 et 559) : quel document, quelle
//! membrane, et ce qu'elle lit d'autre. Gardé avec son accord, dans le dossier de l'application ; jamais
//! dans le `.glucose` : un document envoyé à quelqu'un n'emporte aucun accès.
//!
//! # ACCES-1 — ce qui ne se lit pas est fermé
//!
//! Un champ absent, vide ou d'une autre sorte, et l'accord entier s'ignore : sa clé ne vaut plus rien.
//! Rien ne se devine, et surtout pas un accès plus large.

use crate::agents::json::Json;
use glucose_core::hash::hex_of;
use glucose_core::store::enclos::{Acces, Ouvre};
use glucose_core::types::Id;

/// Le document, par le numéro de son fichier ([`crate::plateforme::numero`]), et ce qu'elle y a.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chez {
    pub document: String,
    pub tableau: Id,
    /// Là où elle écrit.
    pub membrane: Id,
    /// Celles qu'elle ne fait que lire, sur le même tableau.
    pub lues: Vec<Id>,
    /// Voir [`Acces::marque`].
    pub marque: String,
}

impl Chez {
    /// **Un accès neuf**, sous une marque tirée au hasard : deux IA du même nom, sur deux ordinateurs d'un
    /// même canevas partagé, ne donnent jamais le même nom à deux nœuds.
    pub fn neuf(
        document: String,
        (tableau, membrane): (String, String),
        lues: Vec<String>,
    ) -> Result<Self, String> {
        // Seize chiffres : elle précède le nom de chaque nœud posé par cette IA.
        let marque = hex_of(&crate::plateforme::hasard::octets::<32>()?)[..16].to_string();
        Ok(Self {
            document,
            tableau,
            membrane,
            lues,
            marque,
        })
    }

    /// Ce que l'enclos en juge, pour l'IA qui signe ainsi.
    pub fn acces(&self, signature: String) -> Acces {
        Acces {
            tableau: self.tableau.clone(),
            reglages: vec![Ouvre {
                ecrites: vec![self.membrane.clone()],
                lues: self.lues.clone(),
            }],
            marque: self.marque.clone(),
            signature,
        }
    }

    pub(super) fn ecrire(&self) -> Json {
        let Self {
            document,
            tableau,
            membrane,
            lues,
            marque,
        } = self;
        let texte = |t: &String| Json::from(t.as_str());
        Json::objet([
            ("document", texte(document)),
            ("tableau", texte(tableau)),
            ("membrane", texte(membrane)),
            ("lues", Json::Liste(lues.iter().map(texte).collect())),
            ("marque", texte(marque)),
        ])
    }

    pub(super) fn lire(j: &Json) -> Option<Self> {
        let plein = |j: &Json| (j.as_str().filter(|t| !t.is_empty())).map(str::to_string);
        let texte = |cle: &str| plein(j.get(cle)?);
        let lues: Option<Vec<String>> = j.get("lues")?.as_liste()?.iter().map(plein).collect();
        // Une marque qui porterait un « : » ou un « . » ferait passer un nœud d'un autre pour le sien.
        let marque = texte("marque").filter(|m| m.chars().all(|c| c.is_ascii_alphanumeric()))?;
        Some(Self {
            document: texte("document")?,
            tableau: texte("tableau")?,
            membrane: texte("membrane")?,
            lues: lues?,
            marque,
        })
    }
}
