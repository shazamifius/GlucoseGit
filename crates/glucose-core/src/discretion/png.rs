//! **PNG** : des morceaux nommés, chacun avec sa somme.

use super::{droits, exif};

pub(super) const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
/// Ses couleurs, sa taille imprimée, ses images animées. Un nom à grande initiale est l'image elle-même.
const GARDES: [&[u8; 4]; 15] = [
    b"tRNS", b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB", b"cICP", b"mDCV", b"cLLI", b"bKGD",
    b"pHYs", b"sPLT", b"acTL", b"fcTL", b"fdAT",
];
const XMP: &[u8] = b"XML:com.adobe.xmp\0\0\0\0\0";

pub(super) fn alleger(o: &[u8]) -> Vec<u8> {
    let mut sorti = SIGNATURE.to_vec();
    let mut reste = &o[SIGNATURE.len()..];
    while let Some((l, suite)) = reste.split_first_chunk::<4>() {
        let l = u32::from_be_bytes(*l) as usize;
        let Some((nom, corps)) = suite.split_first_chunk::<4>() else {
            break;
        };
        let image = nom[0].is_ascii_uppercase();
        let entier = l.checked_add(4).and_then(|n| corps.split_at_checked(n));
        let Some((corps, apres)) = entier else {
            // Coupée : les points qu'elle a, jamais le reste d'un texte.
            if image {
                sorti.extend(reste);
            }
            break;
        };
        let corps = &corps[..l];
        match nom {
            _ if image || GARDES.contains(&nom) => sorti.extend(&reste[..12 + l]),
            b"eXIf" => ajouter(&mut sorti, nom, exif::alleger(corps)),
            b"tEXt" | b"zTXt" | b"iTXt" if corps.starts_with(b"Copyright\0") => {
                sorti.extend(&reste[..12 + l]);
            }
            b"iTXt" if corps.starts_with(XMP) => {
                let seul = droits(&corps[XMP.len()..]);
                ajouter(&mut sorti, nom, seul.map(|d| [XMP, &d].concat()));
            }
            _ => {}
        }
        reste = apres;
        if nom == b"IEND" {
            break;
        }
    }
    sorti
}

fn ajouter(sorti: &mut Vec<u8>, nom: &[u8; 4], corps: Option<Vec<u8>>) {
    let Some(corps) = corps else {
        return;
    };
    let mut morceau = nom.to_vec();
    morceau.extend(&corps);
    sorti.extend((corps.len() as u32).to_be_bytes());
    sorti.extend(&morceau);
    sorti.extend(somme(&morceau).to_be_bytes());
}

/// Le CRC-32 de PNG, sans table : il ne compte que quelques centaines d'octets.
pub(super) fn somme(o: &[u8]) -> u32 {
    !o.iter().fold(!0, |somme: u32, octet| {
        (0..8).fold(somme ^ u32::from(*octet), |s, _| {
            (s >> 1) ^ (0xEDB8_8320 & (s & 1).wrapping_neg())
        })
    })
}
