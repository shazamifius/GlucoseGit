//! **Une photo ne dit que son image** (🐞 323, fiche 545 § 13) : ce qu'un appareil et un logiciel y ont écrit — où, qui,
//! le numéro de l'appareil — ne part pas chez les autres. L'image n'est ni décodée ni refaite : pas un de ses points ne
//! change, ni son sens, ni ses couleurs.
//!
//! **On garde ce qu'on connaît, on n'ôte pas ce qu'on reconnaît.** Un appareil invente ses propres champs, un logiciel les
//! siens : une liste de ce qui est à cacher serait toujours en retard d'un. Ce qui reste : de quoi dessiner l'image, la
//! marque et le modèle, la date et les réglages de la prise, et **le copyright** — quelqu'un l'a écrit pour qu'il voyage.
//!
//! **Ces octets viennent d'inconnus.** Chaque lecture avance ou s'arrête, aucune n'en suit une autre en arrière, chaque
//! longueur se compare à ce qui est là ; un bloc qui ment ne part pas.

mod exif;
mod heic;
mod jpeg;
mod png;
mod webp;

/// Le plus qu'on garde d'un texte ou d'une liste de nombres : un copyright tient en quelques lignes.
const AU_PLUS: usize = 4096;

/// **La même image, sans ce qu'elle disait de plus.** `None` : ce n'est pas un format qu'on sait lire ici. Vide : elle est abîmée
/// au point qu'on ne sait plus ce qu'elle dit, et elle ne part pas.
pub fn alleger(octets: &[u8]) -> Option<Vec<u8>> {
    if octets.starts_with(&[0xFF, 0xD8]) {
        Some(jpeg::alleger(octets))
    } else if octets.starts_with(png::SIGNATURE) {
        Some(png::alleger(octets))
    } else if octets.starts_with(b"RIFF") && octets.get(8..12) == Some(b"WEBP") {
        Some(webp::alleger(octets))
    } else if heic::en_est_un(octets) {
        Some(heic::alleger(octets).unwrap_or_default())
    } else {
        None
    }
}

/// Le copyright d'un bloc XMP, seul dans un bloc neuf.
fn droits(xmp: &[u8]) -> Option<Vec<u8>> {
    let debut = trouver(xmp, b"<dc:rights>")?;
    let reste = &xmp[debut..];
    let fin = trouver(reste, FIN_DES_DROITS)? + FIN_DES_DROITS.len();
    if fin > AU_PLUS {
        return None;
    }
    let mut seul = AVANT_LES_DROITS.to_vec();
    seul.extend(&reste[..fin]);
    seul.extend(APRES_LES_DROITS);
    Some(seul)
}

const FIN_DES_DROITS: &[u8] = b"</dc:rights>";
const AVANT_LES_DROITS: &[u8] = b"<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
    xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" \
    xmlns:dc=\"http://purl.org/dc/elements/1.1/\">";
const APRES_LES_DROITS: &[u8] = b"</rdf:Description></rdf:RDF></x:xmpmeta>";

fn trouver(dans: &[u8], quoi: &[u8]) -> Option<usize> {
    dans.windows(quoi.len()).position(|f| f == quoi)
}

#[cfg(test)]
mod tests;
