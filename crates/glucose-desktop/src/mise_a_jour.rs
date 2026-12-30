//! **La mise à jour, son cœur** : ce qui garantit qu'on ne perd jamais une version (fiche 44
//! § 4).
//!
//! # Le format et la clé de Tauri
//!
//! Glucose Tauri lit `latest.json` et vérifie une signature minisign par sa clé publique.
//! Glucose Rust lit le **même** fichier et vérifie par la **même** clé : la bascule est sans
//! couture, et il n'y a qu'une clé à garder — la sienne, que personne d'autre ne lit.
//!
//! Ce module est le cœur, sans réseau : lire le fichier, dire si une version est à proposer, et
//! vérifier ce qu'on a téléchargé. **Rien ne s'installe qui ne soit signé**, et une version ne
//! fait que monter : un fichier qui proposerait la même ou une plus ancienne ne propose rien.

pub mod application_mac;
pub mod cycle;
pub mod installation;
pub mod origine;
#[cfg(target_os = "linux")]
pub mod paquet;
pub mod version;

use glucose_core::encodage::base64;
use glucose_core::persist::tauri::{json, Valeur};
use std::fmt;
use version::Version;

/// **La clé publique de Glucose** — celle de Tauri, telle que sa configuration la porte : le
/// base64 du fichier de clé minisign (« minisign public key: AF7A8A0B124C1ABD »). Publique :
/// elle ne signe rien, elle vérifie.
pub const CLE_PUBLIQUE: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEFGN0E4QTBCMTI0QzFBQkQKUldTOUdrd1NDNHA2ci96UEtEaHdadlgvdnZTSkJDcFA3YjlPS2g4RmllOGlNMVVUN1NKaEpVVGsK";

/// Ce que le fichier de mise à jour propose pour cette machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposition {
    pub version: Version,
    pub notes: String,
    /// D'où télécharger l'installeur.
    pub url: String,
    /// Sa signature : le base64 du fichier `.sig` entier, comme Tauri l'écrit.
    pub signature: String,
}

/// Pourquoi une mise à jour ne se propose pas, ou ne s'installe pas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refus {
    /// Le fichier ne se lit pas : ce qui manque.
    Illisible(&'static str),
    /// Le fichier ne propose rien pour cette plateforme.
    SansCettePlateforme(String),
    /// Ce qu'on a téléchargé n'est pas signé par la clé : pourquoi.
    NonSigne(&'static str),
    /// La clé a bien signé ces octets, mais pour une autre version que l'annoncée : celle que la signature nomme.
    AutreVersion(Option<Version>),
}

impl fmt::Display for Refus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refus::Illisible(quoi) => write!(f, "fichier de mise à jour illisible : {quoi}"),
            Refus::SansCettePlateforme(p) => write!(f, "aucune mise à jour pour {p}"),
            Refus::NonSigne(pourquoi) => write!(f, "mise à jour refusée : {pourquoi}"),
            Refus::AutreVersion(Some(v)) => {
                write!(f, "mise à jour refusée : ce fichier est Glucose {v}")
            }
            Refus::AutreVersion(None) => {
                write!(f, "mise à jour refusée : ce fichier ne dit pas sa version")
            }
        }
    }
}

/// **La clé de cette machine dans le fichier** : `{système}-{architecture}`, comme Tauri
/// l'écrit (`windows-x86_64`, `darwin-aarch64`, `linux-x86_64`…).
pub fn plateforme() -> String {
    plateforme_de(std::env::consts::OS, std::env::consts::ARCH)
}

/// La clé d'un système et d'une architecture, aux noms de Tauri.
pub fn plateforme_de(systeme: &str, architecture: &str) -> String {
    let systeme = match systeme {
        "macos" => "darwin",
        autre => autre,
    };
    let architecture = match architecture {
        "x86" => "i686",
        "arm" => "armv7",
        autre => autre,
    };
    format!("{systeme}-{architecture}")
}

/// **Ce que le fichier propose à la version `courante`** sous la première de ces `cles` qu'il
/// porte — dans l'ordre de Tauri, celle de la forme d'installation puis celle de la plateforme
/// ([`installation::Installation::cles`]). Rien si sa version n'est pas strictement plus grande.
pub fn proposition(
    texte: &str,
    courante: &Version,
    cles: &[String],
) -> Result<Option<Proposition>, Refus> {
    let Some((v, version)) = plus_recente(texte, courante)? else {
        return Ok(None);
    };
    let plateformes = v.champ("platforms");
    let cible = cles
        .iter()
        .find_map(|c| plateformes.and_then(|p| p.champ(c)))
        .ok_or_else(|| Refus::SansCettePlateforme(cles.join(" ou ")))?;
    let url = cible.texte("url").ok_or(Refus::Illisible("l'adresse"))?;
    let signature = cible
        .texte("signature")
        .ok_or(Refus::Illisible("la signature"))?;
    Ok(Some(Proposition {
        version,
        notes: v.texte("notes").unwrap_or_default().to_string(),
        url: url.to_string(),
        signature: signature.to_string(),
    }))
}

/// Le fichier lu et sa version, si elle dépasse la `courante`.
fn plus_recente(texte: &str, courante: &Version) -> Result<Option<(Valeur, Version)>, Refus> {
    let v = json::lire(texte).map_err(|_| Refus::Illisible("ce n'est pas du JSON"))?;
    let version =
        (v.texte("version").and_then(Version::lire)).ok_or(Refus::Illisible("sa version"))?;
    Ok((version > *courante).then_some((v, version)))
}

/// **Ce que Nix installerait de plus récent** : la version que nomme `nix/publie.json`. Nix la télécharge et la vérifie
/// lui-même : il n'y a ici ni adresse, ni signature.
pub fn proposition_de_nix(texte: &str, courante: &Version) -> Result<Option<Proposition>, Refus> {
    Ok(
        plus_recente(texte, courante)?.map(|(_, version)| Proposition {
            version,
            notes: String::new(),
            url: String::new(),
            signature: String::new(),
        }),
    )
}

/// **Vérifie ce qu'on a téléchargé** contre sa signature, par la clé — l'une et l'autre en base64
/// du fichier entier, comme Tauri les écrit. Les signatures préhachées (`ED`) et historiques
/// (`Ed`) passent, comme chez Tauri.
///
/// Rend **la version que la signature nomme** : c'est à elle, et non à ce que `latest.json` annonce, de dire ce que sont ces
/// octets (🐞 477).
pub fn verifier(octets: &[u8], signature: &str, cle: &str) -> Result<Option<Version>, Refus> {
    let texte = |b64: &str| base64(b64).and_then(|o| String::from_utf8(o).ok());
    let cle = texte(cle)
        .and_then(|t| minisign_verify::PublicKey::decode(&t).ok())
        .ok_or(Refus::NonSigne("la clé est illisible"))?;
    let signature = texte(signature)
        .and_then(|t| minisign_verify::Signature::decode(&t).ok())
        .ok_or(Refus::NonSigne("la signature est illisible"))?;
    cle.verify(octets, &signature, true)
        .map_err(|_| Refus::NonSigne("la signature ne correspond pas"))?;
    Ok(version_nommee(signature.trusted_comment()))
}

/// La version du fichier que le signataire de Tauri nomme dans son commentaire, signé avec le reste : `file:Glucose_2.0.1_…`,
/// ou `file:Glucose-2.0.1-1.x86_64.rpm`. Chaque version publiée le porte.
fn version_nommee(commentaire: &str) -> Option<Version> {
    let nom = (commentaire.split('\t')).find_map(|mot| mot.strip_prefix("file:"))?;
    let version = match nom.strip_prefix("Glucose_") {
        Some(reste) => reste.split_once('_')?.0,
        None => nom.strip_prefix("Glucose-")?.rsplit_once('-')?.0,
    };
    Version::lire(version)
}

#[cfg(test)]
pub(crate) mod tests;
