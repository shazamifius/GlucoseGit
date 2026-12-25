//! **Un EXIF refait de ce qu'on connaît** : un petit TIFF, dont les valeurs sont rangées par numéros dans deux listes. Le lieu
//! est dans une troisième, qu'on ne lit même pas.

use super::AU_PLUS;

const COPYRIGHT: u16 = 0x8298;
/// Où est la seconde liste, celle de la prise de vue.
const LA_PRISE: u16 = 0x8769;
/// La marque, le modèle, le sens de l'image.
const DE_L_IMAGE: [u16; 4] = [0x010F, 0x0110, 0x0112, COPYRIGHT];
/// Le temps de pose, l'ouverture, la sensibilité, la date, la focale, l'espace de couleurs, le modèle de l'objectif.
const DE_LA_PRISE: [u16; 7] = [0x829A, 0x829D, 0x8827, 0x9003, 0x920A, 0xA001, 0xA434];

/// Une valeur : son numéro, son genre, combien, et ses octets tels quels.
struct Valeur<'a> {
    numero: u16,
    genre: [u8; 2],
    combien: u32,
    octets: &'a [u8],
}

struct Tiff<'a> {
    octets: &'a [u8],
    gros: bool,
}

/// Le même EXIF, réduit ; `None` : il ne se lit pas, ou n'a rien à garder.
pub(super) fn alleger(octets: &[u8]) -> Option<Vec<u8>> {
    let gros = match octets.get(..4)? {
        b"II*\0" => false,
        b"MM\0*" => true,
        _ => return None,
    };
    let t = Tiff { octets, gros };
    let image = t.u32(4)?;
    let mut de_l_image = t.valeurs(image, &DE_L_IMAGE);
    let prise = (t.valeurs(image, &[LA_PRISE]).first()).and_then(|v| t.nombre(v.octets));
    let de_la_prise = prise.map_or(Vec::new(), |ou| t.valeurs(ou, &DE_LA_PRISE));
    if de_l_image.is_empty() && de_la_prise.is_empty() {
        return None;
    }
    let mut sorti = octets[..4].to_vec();
    sorti.extend(t.ecrire(8));
    if de_la_prise.is_empty() {
        sorti.extend(t.liste(&de_l_image, 8));
        return Some(sorti);
    }
    // La seconde liste suit la première, qui dit où.
    let place = |ou: usize| t.ecrire(ou as u32);
    let vers = |octets| Valeur {
        numero: LA_PRISE,
        genre: t.genre(4),
        combien: 1,
        octets,
    };
    let zero = place(0);
    de_l_image.push(vers(&zero));
    let ou = 8 + t.liste(&de_l_image, 8).len();
    let la = place(ou);
    de_l_image.pop();
    de_l_image.push(vers(&la));
    sorti.extend(t.liste(&de_l_image, 8));
    sorti.extend(t.liste(&de_la_prise, ou));
    Some(sorti)
}

impl<'a> Tiff<'a> {
    fn nombre(&self, o: &[u8]) -> Option<u32> {
        let o: [u8; 4] = o.get(..4)?.try_into().ok()?;
        Some(match self.gros {
            true => u32::from_be_bytes(o),
            false => u32::from_le_bytes(o),
        })
    }

    fn u32(&self, ou: usize) -> Option<u32> {
        self.nombre(self.octets.get(ou..)?)
    }

    fn u16(&self, o: [u8; 2]) -> u16 {
        match self.gros {
            true => u16::from_be_bytes(o),
            false => u16::from_le_bytes(o),
        }
    }

    fn ecrire(&self, n: u32) -> [u8; 4] {
        match self.gros {
            true => n.to_be_bytes(),
            false => n.to_le_bytes(),
        }
    }

    fn genre(&self, n: u16) -> [u8; 2] {
        match self.gros {
            true => n.to_be_bytes(),
            false => n.to_le_bytes(),
        }
    }

    /// Celles des `voulues` que cette liste a, chacune une fois, dans l'ordre de leurs numéros.
    fn valeurs(&self, ou: u32, voulues: &[u16]) -> Vec<Valeur<'a>> {
        let liste = self.octets.get(ou as usize..).unwrap_or_default();
        let Some((combien, liste)) = liste.split_first_chunk::<2>() else {
            return Vec::new();
        };
        let lignes = liste
            .as_chunks::<12>()
            .0
            .iter()
            .take(self.u16(*combien).into());
        let mut lues: Vec<Valeur> = lignes
            .filter_map(|ligne| self.valeur(ligne))
            .filter(|v| voulues.contains(&v.numero))
            .collect();
        lues.sort_by_key(|v| v.numero);
        lues.dedup_by_key(|v| v.numero);
        lues
    }

    fn valeur(&self, ligne: &'a [u8; 12]) -> Option<Valeur<'a>> {
        let genre = [ligne[2], ligne[3]];
        // Un octet, un texte, un nombre de deux, de quatre, une fraction.
        let taille = match self.u16(genre) {
            1 | 2 | 7 => 1,
            3 => 2,
            4 | 9 => 4,
            5 | 10 => 8,
            _ => return None,
        };
        let combien = self.nombre(&ligne[4..])?;
        let poids = (combien as usize).checked_mul(taille)?;
        let octets = match poids {
            0 => return None,
            1..=4 => &ligne[8..8 + poids],
            5..=AU_PLUS => {
                let ou = self.nombre(&ligne[8..])? as usize;
                self.octets.get(ou..)?.get(..poids)?
            }
            _ => return None,
        };
        Some(Valeur {
            numero: self.u16([ligne[0], ligne[1]]),
            genre,
            combien,
            octets,
        })
    }

    /// Cette liste, écrite à cette place : ses lignes, aucune suivante, puis ce qui n'y tient pas.
    fn liste(&self, valeurs: &[Valeur], ou: usize) -> Vec<u8> {
        let mut lignes = self.genre(valeurs.len() as u16).to_vec();
        let ailleurs = ou + 2 + 12 * valeurs.len() + 4;
        let mut suite: Vec<u8> = Vec::new();
        for v in valeurs {
            lignes.extend(self.genre(v.numero));
            lignes.extend(v.genre);
            lignes.extend(self.ecrire(v.combien));
            if v.octets.len() <= 4 {
                lignes.extend(v.octets);
                lignes.resize(lignes.len() + 4 - v.octets.len(), 0);
            } else {
                lignes.extend(self.ecrire((ailleurs + suite.len()) as u32));
                suite.extend(v.octets);
                suite.resize(suite.len().next_multiple_of(2), 0);
            }
        }
        lignes.extend([0; 4]);
        lignes.extend(suite);
        lignes
    }
}
