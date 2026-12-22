//! **Dans quel encodage un fichier de texte est écrit** (🐞 221, fiche 471) : un vieux script garde ses accents en entrant, et ne ment
//! pas en ressortant.
//!
//! Un fichier qui n'est pas de l'UTF-8 perdait chacun de ses accents dès le dépôt. Il se lit désormais, dans cet ordre : la marque
//! d'UTF-16 ; l'encodage que le fichier **déclare** (`# -*- coding: latin-1 -*-`, `<?xml encoding="…"?>`, `<meta charset="…">`),
//! celui dont son interprète se servira ; l'UTF-8 ; sinon Windows-1252, où chaque octet a un signe.
//!
//! **Il ressort dans l'encodage qu'il déclare**, au bit près si rien n'a changé ; sinon en UTF-8. Un signe neuf que l'encodage
//! déclaré ne sait pas écrire fait passer le fichier en UTF-8, et sa déclaration avec lui.

use super::{readable, Readable};
use std::borrow::Cow;
use std::ops::Range;

/// Ce qu'il faut dire à celui qui dépose.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Remarque {
    /// Lu dans cet encodage, il ressortira en UTF-8.
    Converti(&'static str),
    /// Il déclare un encodage que Glucose ne sait pas afficher ; ses octets sont tous là.
    Inconnu(String),
}

/// Les signes de Windows-1252 de `0x80` à `0x9F` ; ailleurs, un octet est le numéro de son signe. Les cinq places que
/// Microsoft laisse vides gardent leur numéro, comme dans la norme du Web (WHATWG) : aucun octet ne se perd.
const HAUT_1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

/// Ce que vaut le nom d'un encodage déclaré.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Declare {
    /// L'UTF-8, ou l'ASCII qu'il contient.
    Utf8,
    /// L'UTF-16 ou l'UTF-32 : le fichier n'en est plus, une fois lu.
    Large,
    Windows1252,
    /// Un octet, un signe, du même numéro.
    Latin1,
    Inconnu,
}

impl Declare {
    fn de(nom: &str) -> Self {
        let nu: String = (nom.chars().filter(char::is_ascii_alphanumeric))
            .map(|c| c.to_ascii_lowercase())
            .collect();
        match nu.as_str() {
            "utf8" | "utf8sig" | "ascii" | "usascii" => Self::Utf8,
            "cp1252" | "windows1252" => Self::Windows1252,
            "latin1" | "latin" | "l1" | "iso88591" => Self::Latin1,
            n if n.starts_with("utf") || n.starts_with("ucs") => Self::Large,
            _ => Self::Inconnu,
        }
    }
}

/// Où ce fichier nomme son encodage, dans ses premières lignes.
fn declaration(nom: &str, texte: &str) -> Option<Range<usize>> {
    let Some(Readable::Fenced(langage)) = readable(nom) else {
        return None;
    };
    let apres = match langage {
        // PEP 263 : un commentaire, l'une des deux premières lignes.
        "python" | "ruby" => {
            let mut debut = 0;
            texte.split_inclusive('\n').take(2).find_map(|ligne| {
                let ici = debut;
                debut += ligne.len();
                let mot = ligne
                    .trim_start()
                    .starts_with('#')
                    .then(|| ligne.find("coding"))??;
                let suite = &ligne[mot + "coding".len()..];
                let suite = suite.strip_prefix([':', '='])?;
                Some(ici + ligne.len() - suite.trim_start_matches([' ', '\t']).len())
            })?
        }
        "xml" => {
            let tete = texte
                .starts_with("<?xml")
                .then(|| texte.split("?>").next())??;
            tete.find("encoding=")? + "encoding=".len()
        }
        "html" => {
            let tete = super::truncate_on_char_boundary(texte, 1024);
            tete.to_ascii_lowercase().find("charset=")? + "charset=".len()
        }
        _ => return None,
    };
    let reste = texte[apres..].trim_start_matches(['"', '\'']);
    let debut = texte.len() - reste.len();
    let long = reste.find(|c: char| !(c.is_ascii_alphanumeric() || "-_.".contains(c)));
    let fin = debut + long.unwrap_or(reste.len());
    (debut < fin).then_some(debut..fin)
}

/// **Lit les octets d'un fichier de texte** ; `coupe` dit que ce n'en est que le début, et que son dernier signe peut y être à moitié.
pub fn lire(nom: &str, octets: &[u8], coupe: bool) -> (String, Option<Remarque>) {
    if let [0xFF, 0xFE, suite @ ..] | [0xFE, 0xFF, suite @ ..] = octets {
        let gros = octets[0] == 0xFE;
        let unites = suite.as_chunks::<2>().0.iter().map(|p| match gros {
            true => u16::from_be_bytes(*p),
            false => u16::from_le_bytes(*p),
        });
        let signes = char::decode_utf16(unites).map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER));
        return (signes.collect(), Some(Remarque::Converti("UTF-16")));
    }
    let latin = |o: &u8| char::from(*o);
    if !octets.starts_with("\u{feff}".as_bytes()) {
        let tete: String = octets.iter().take(1024).map(latin).collect();
        if let Some(ou) = declaration(nom, &tete) {
            match Declare::de(&tete[ou.clone()]) {
                Declare::Utf8 | Declare::Large => {}
                Declare::Windows1252 => return (octets.iter().map(signe_1252).collect(), None),
                Declare::Latin1 => return (octets.iter().map(latin).collect(), None),
                Declare::Inconnu => {
                    let remarque = Remarque::Inconnu(tete[ou].to_string());
                    return (octets.iter().map(latin).collect(), Some(remarque));
                }
            }
        }
    }
    match std::str::from_utf8(octets) {
        Ok(texte) => (texte.to_string(), None),
        Err(e) if coupe && e.error_len().is_none() => {
            let entier = String::from_utf8_lossy(&octets[..e.valid_up_to()]);
            (entier.into_owned(), None)
        }
        Err(_) => (
            octets.iter().map(signe_1252).collect(),
            Some(Remarque::Converti("Windows-1252")),
        ),
    }
}

fn signe_1252(octet: &u8) -> char {
    match octet {
        0x80..=0x9F => HAUT_1252[usize::from(octet - 0x80)],
        o => char::from(*o),
    }
}

fn octet_1252(signe: char) -> Option<u8> {
    match HAUT_1252.iter().position(|&c| c == signe) {
        Some(rang) => Some(0x80 + rang as u8),
        None => (u8::try_from(signe).ok()).filter(|o| !(0x80..=0x9F).contains(o)),
    }
}

/// **Les octets d'un script qui sort**, dans l'encodage qu'il déclare — ou en UTF-8, et il le déclare alors.
pub fn ecrire<'a>(nom: &str, texte: &'a str) -> Cow<'a, [u8]> {
    let tel_quel = Cow::Borrowed(texte.as_bytes());
    if texte.starts_with('\u{feff}') {
        return tel_quel;
    }
    let Some(ou) = declaration(nom, texte) else {
        return tel_quel;
    };
    let octets: Option<Vec<u8>> = match Declare::de(&texte[ou.clone()]) {
        Declare::Utf8 => return tel_quel,
        Declare::Large => None,
        Declare::Windows1252 => texte.chars().map(octet_1252).collect(),
        Declare::Latin1 | Declare::Inconnu => texte.chars().map(|c| u8::try_from(c).ok()).collect(),
    };
    Cow::Owned(octets.unwrap_or_else(|| {
        [&texte[..ou.start], "utf-8", &texte[ou.end..]]
            .concat()
            .into_bytes()
    }))
}

#[cfg(test)]
mod tests;
