//! **Ce qu'un programme bâti sur Chromium glisse** — VS Code, un navigateur : les données qu'il garde pour lui, et ce qui
//! prouve qu'une adresse de fichier ne vient pas d'une page web.
//!
//! # Sous Windows, aucune étiquette ne prouve rien
//!
//! Firefox laisse une page offrir n'importe quel type sous son propre nom : l'adresse `file://`, et jusqu'à celui où
//! Chromium écrit d'où vient le glisser. Ce qui ne s'imite pas, c'est **le contenu** : VS Code livre une copie du
//! fichier. L'adresse n'est crue que si le fichier qu'elle désigne a ce contenu-là ([`meme_contenu`]) — une page qui le
//! connaît déjà n'apprend rien.

#[cfg(any(windows, test))]
use std::path::{Path, PathBuf};

/// La liste des fichiers glissés, dans VS Code : un JSON d'adresses. Un dossier n'y est pas.
pub(super) const LISTE_DE_VSCODE: &str = "ResourceURLs";
/// Tout ce que VS Code glisse de sa liste, dossiers compris : une adresse par ligne.
#[cfg(any(windows, test))]
const TOUT_DE_VSCODE: &str = "application/vnd.code.uri-list";

/// Ce que Glucose dit d'un onglet de VS Code.
pub(super) const UN_ONGLET: &str =
    "Un onglet de VS Code ne se prend pas : glisse le fichier depuis la liste \
                                    des fichiers de VS Code, ou copie son texte";
/// Ce que Glucose dit de données que seule leur page sait lire.
pub(super) const ILLISIBLE: &str = "Glucose ne sait pas lire ce que tu viens de glisser";

/// Ce qu'il faut dire de données de Chromium que rien n'accompagne.
pub(super) fn refus(donnees: &[u8]) -> &'static str {
    if donnee_de(donnees, LISTE_DE_VSCODE).is_some() {
        UN_ONGLET
    } else {
        ILLISIBLE
    }
}

/// Combien de fichiers et de dossiers VS Code dit glisser.
#[cfg(any(windows, test))]
pub(super) fn combien_de_vscode(donnees: &[u8]) -> usize {
    let tout = donnee_de(donnees, TOUT_DE_VSCODE).unwrap_or_default();
    tout.lines().filter(|l| !l.trim().is_empty()).count()
}

/// **Le chemin d'une adresse `file:///C:/…`**, sous Windows. Une lettre de lecteur, sinon rien : `file://machine/…`
/// irait frapper chez une autre machine, et lui donner de quoi connaître le compte de l'utilisateur.
#[cfg(any(windows, test))]
pub(super) fn chemin_de_windows(adresse: &str) -> Option<PathBuf> {
    let reste = adresse.lines().next()?.trim().strip_prefix("file:///")?;
    let clair = sans_pourcents(reste.split('#').next()?)?.replace('/', "\\");
    let (lettre, suite) = clair.split_once(':')?;
    let permis = |c: char| !c.is_control() && !":*?\"<>|".contains(c);
    let un_lecteur = lettre.len() == 1 && lettre.starts_with(|c: char| c.is_ascii_alphabetic());
    (un_lecteur && suite.starts_with('\\') && suite.chars().all(permis)).then(|| clair.into())
}

/// Chaque `%XX` redevient son octet ; rien, si ce n'est pas de l'UTF-8.
#[cfg(any(windows, test))]
fn sans_pourcents(texte: &str) -> Option<String> {
    let mut morceaux = texte.split('%');
    let mut octets = morceaux.next()?.as_bytes().to_vec();
    for morceau in morceaux {
        octets.push(u8::from_str_radix(morceau.get(..2)?, 16).ok()?);
        octets.extend(morceau.get(2..)?.bytes());
    }
    String::from_utf8(octets).ok()
}

/// **Aucun lien sur ce chemin** : un lien peut mener chez une autre machine, et le suivre pour voir où il va, c'est déjà
/// y aller. Chaque dossier se regarde lui-même, du disque vers le fichier, sans jamais suivre.
#[cfg(any(windows, test))]
pub(super) fn sans_lien(chemin: &Path) -> bool {
    let mut etapes: Vec<&Path> = chemin.ancestors().collect();
    etapes.reverse();
    etapes
        .iter()
        .all(|etape| std::fs::symlink_metadata(etape).is_ok_and(|m| !m.file_type().is_symlink()))
}

/// **Ce fichier a-t-il exactement ce contenu ?** Sa taille d'abord : un fichier d'une autre taille ne se lit pas, et la
/// lecture s'arrête à celle de la copie, même s'il grandit entre-temps. À ne demander que d'un chemin [`sans_lien`].
#[cfg(any(windows, test))]
pub(super) fn meme_contenu(chemin: &Path, contenu: &[u8]) -> bool {
    use std::io::Read;
    let taille = contenu.len() as u64;
    let Ok(fichier) = std::fs::File::open(chemin) else {
        return false;
    };
    let mut lu = Vec::new();
    fichier
        .metadata()
        .is_ok_and(|m| m.is_file() && m.len() == taille)
        && fichier.take(taille + 1).read_to_end(&mut lu).is_ok()
        && lu == contenu
}

/// **La valeur d'un type**, dans les données de Chromium : une taille, un compte, puis des paires de textes en UTF-16,
/// chacun précédé de sa longueur et calé sur quatre octets (`base::Pickle`). Chromium écrit les types en minuscules.
pub(super) fn donnee_de(octets: &[u8], cherche: &str) -> Option<String> {
    let mut reste = octets.get(4..)?;
    let combien = entier(&mut reste)?;
    for _ in 0..combien {
        let (genre, valeur) = (texte_large(&mut reste)?, texte_large(&mut reste)?);
        if genre.eq_ignore_ascii_case(cherche) {
            return Some(valeur);
        }
    }
    None
}

fn entier(reste: &mut &[u8]) -> Option<usize> {
    let (tete, suite) = reste.split_first_chunk::<4>()?;
    *reste = suite;
    usize::try_from(u32::from_le_bytes(*tete)).ok()
}

fn texte_large(reste: &mut &[u8]) -> Option<String> {
    let taille = entier(reste)?.checked_mul(2)?;
    let mots = reste.get(..taille)?.as_chunks::<2>().0;
    let mots: Vec<u16> = mots.iter().map(|m| u16::from_le_bytes(*m)).collect();
    *reste = reste.get(taille.next_multiple_of(4)..).unwrap_or_default();
    Some(String::from_utf16_lossy(&mots))
}

#[cfg(test)]
pub(super) mod tests;
