//! **WebP** : des morceaux nommés dans une enveloppe qui dit sa taille, et ce qu'elle porte.

use super::{droits, exif};

const EXIF: u8 = 0x08;
const XMP: u8 = 0x04;

pub(super) fn alleger(o: &[u8]) -> Vec<u8> {
    let mut sorti = o[..12].to_vec();
    let (mut reste, mut porte, mut entete) = (&o[12..], 0, None);
    while let Some((nom, suite)) = reste.split_first_chunk::<4>() {
        let Some((l, suite)) = suite.split_first_chunk::<4>() else {
            break;
        };
        let l = u32::from_le_bytes(*l) as usize;
        let image = matches!(
            nom,
            b"VP8 " | b"VP8L" | b"VP8X" | b"ALPH" | b"ANIM" | b"ANMF" | b"ICCP"
        );
        let Some((corps, apres)) = suite.split_at_checked(l) else {
            // Coupée : les points qu'elle a, jamais le reste d'un texte.
            if image {
                sorti.extend(reste);
            }
            break;
        };
        match nom {
            b"EXIF" => {
                let nu = corps.strip_prefix(b"Exif\0\0").unwrap_or(corps);
                porte |= ajouter(&mut sorti, nom, exif::alleger(nu), EXIF);
            }
            b"XMP " => porte |= ajouter(&mut sorti, nom, droits(corps), XMP),
            _ if image => {
                if nom == b"VP8X" && l > 0 {
                    entete = Some(sorti.len() + 8);
                }
                ajouter(&mut sorti, nom, Some(corps.to_vec()), 0);
            }
            _ => {}
        }
        // Un morceau impair a un octet de plus.
        reste = apres.get(l % 2..).unwrap_or_default();
    }
    if let Some(ou) = entete {
        sorti[ou] = sorti[ou] & !(EXIF | XMP) | porte;
    }
    let taille = (sorti.len() - 8) as u32;
    sorti[4..8].copy_from_slice(&taille.to_le_bytes());
    sorti
}

/// Rend ce que l'enveloppe dit porter désormais.
fn ajouter(sorti: &mut Vec<u8>, nom: &[u8; 4], corps: Option<Vec<u8>>, porte: u8) -> u8 {
    let Some(corps) = corps else {
        return 0;
    };
    sorti.extend(nom);
    sorti.extend((corps.len() as u32).to_le_bytes());
    sorti.extend(&corps);
    sorti.resize(sorti.len().next_multiple_of(2), 0);
    porte
}
