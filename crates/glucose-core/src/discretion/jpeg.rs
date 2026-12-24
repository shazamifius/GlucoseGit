//! **JPEG** : des segments, chacun derrière sa marque, puis les points, puis la fin. Ce qui suit la fin — une seconde image,
//! une courte vidéo, chacune avec son lieu — n'est pas l'image.

use super::{droits, exif};

const EXIF: &[u8] = b"Exif\0\0";
const XMP: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const PHOTOSHOP: &[u8] = b"Photoshop 3.0\0";
const FIN: u8 = 0xD9;
const LES_POINTS: u8 = 0xDA;

pub(super) fn alleger(o: &[u8]) -> Vec<u8> {
    let mut sorti = o[..2].to_vec();
    let (mut ici, mut points) = (2, false);
    while let Some(la) = marque(o, ici) {
        // Entre deux segments, rien n'a de sens ; derrière celui des points, ce sont eux.
        if points {
            sorti.extend(&o[ici..la]);
        }
        let quoi = o[la + 1];
        let corps = match quoi {
            FIN => None,
            _ => longueur(o, la + 2).and_then(|l| o.get(la + 4..la + 2 + l)),
        };
        let Some(corps) = corps else {
            ici = o.len();
            break;
        };
        if let Some(garde) = garder(quoi, corps) {
            if let Ok(l) = u16::try_from(garde.len() + 2) {
                sorti.extend([0xFF, quoi]);
                sorti.extend(l.to_be_bytes());
                sorti.extend(&*garde);
            }
        }
        (ici, points) = (la + 4 + corps.len(), quoi == LES_POINTS);
    }
    // Coupée avant sa fin : les points qu'elle a.
    if points {
        sorti.extend(&o[ici..]);
    }
    sorti.extend([0xFF, FIN]);
    sorti
}

/// La prochaine marque d'un segment, à partir d'ici. Un `FF` suivi d'un zéro est un point ; les autres sautés n'ont pas de
/// longueur.
fn marque(o: &[u8], ici: usize) -> Option<usize> {
    let sans = |m: u8| matches!(m, 0x00 | 0x01 | 0xD0..=0xD8 | 0xFF);
    let reste = o.get(ici..)?;
    let la = (reste.windows(2)).position(|p| p[0] == 0xFF && !sans(p[1]));
    la.map(|la| ici + la)
}

/// Une longueur se compte elle-même : deux au moins.
fn longueur(o: &[u8], ou: usize) -> Option<usize> {
    let l = u16::from_be_bytes(o.get(ou..ou + 2)?.try_into().ok()?);
    (l >= 2).then_some(l.into())
}

/// Ce qui part de ce segment. Les seize derniers genres et le commentaire sont à qui veut : on y garde ce qu'on connaît.
fn garder(quoi: u8, corps: &[u8]) -> Option<std::borrow::Cow<'_, [u8]>> {
    let avec = |debut: &[u8], suite: Vec<u8>| [debut, &suite].concat().into();
    match quoi {
        // Le sien peut porter une vignette, celle d'avant un recadrage.
        0xE0 if corps.starts_with(b"JFIF\0") => Some(avec(corps.get(..12)?, vec![0, 0])),
        0xE1 if corps.starts_with(EXIF) => {
            exif::alleger(&corps[EXIF.len()..]).map(|e| avec(EXIF, e))
        }
        0xE1 if corps.starts_with(XMP) => droits(&corps[XMP.len()..]).map(|d| avec(XMP, d)),
        0xE2 if corps.starts_with(b"ICC_PROFILE\0") => Some(corps.into()),
        0xED if corps.starts_with(PHOTOSHOP) => {
            droits_de_presse(&corps[PHOTOSHOP.len()..]).map(|d| avec(PHOTOSHOP, d))
        }
        // Comment ses couleurs se lisent.
        0xEE if corps.starts_with(b"Adobe") => Some(corps.into()),
        0xE0..=0xEF | 0xFE => None,
        _ => Some(corps.into()),
    }
}

/// **Le copyright des agences de presse** : une ressource de Photoshop, faite de fiches numérotées. Reste celle-là, et celle
/// qui dit dans quel alphabet elle s'écrit.
fn droits_de_presse(mut o: &[u8]) -> Option<Vec<u8>> {
    loop {
        let reste = o.strip_prefix(b"8BIM")?;
        let (numero, reste) = reste.split_first_chunk::<2>()?;
        let nom = (1 + usize::from(*reste.first()?)).next_multiple_of(2);
        let (l, reste) = reste.get(nom..)?.split_first_chunk::<4>()?;
        let l = u32::from_be_bytes(*l) as usize;
        if *numero != [0x04, 0x04] {
            o = reste.get(l.checked_next_multiple_of(2)?..)?;
            continue;
        }
        let (mut fiches, mut gardees) = (reste.get(..l)?, Vec::new());
        while let Some(([0x1C, livre, numero, a, b], suite)) = fiches.split_first_chunk::<5>() {
            let l = usize::from(u16::from_be_bytes([*a, *b]));
            let Some((_, apres)) = suite.split_at_checked(l) else {
                break;
            };
            if matches!((livre, numero), (1, 90) | (2, 116)) {
                gardees.extend(&fiches[..5 + l]);
            }
            fiches = apres;
        }
        trouve_le_copyright(&gardees)?;
        let mut seule = b"8BIM\x04\x04\0\0".to_vec();
        seule.extend((gardees.len() as u32).to_be_bytes());
        seule.extend(&gardees);
        seule.resize(seule.len().next_multiple_of(2), 0);
        return Some(seule);
    }
}

fn trouve_le_copyright(fiches: &[u8]) -> Option<usize> {
    super::trouver(fiches, &[0x1C, 2, 116])
}
