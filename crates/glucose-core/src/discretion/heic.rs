//! **HEIC et AVIF**, les photos d'iPhone : des boîtes, dont une table dit où est chaque élément — l'image et ses morceaux, sa
//! vignette, son EXIF, son XMP — par sa place dans le fichier. Rien ne peut donc y changer de place : ce qui ne doit pas partir
//! se recouvre là où il est.

use super::{droits, exif};
use std::collections::HashMap;
use std::ops::Range;

/// Ce qu'une photo de ce genre se dit être.
const MARQUES: [&[u8; 4]; 10] = [
    b"heic", b"heix", b"heim", b"heis", b"hevc", b"hevx", b"mif1", b"msf1", b"avif", b"avis",
];
/// Les boîtes du dessus qui font l'image. Les autres (une séquence, ce qu'un appareil ajoute) se recouvrent.
const DU_DESSUS: [&[u8; 4]; 5] = [b"ftyp", b"meta", b"mdat", b"free", b"skip"];
/// Les éléments qui sont des points, ou disent comment les assembler.
const DES_POINTS: [&[u8; 4]; 9] = [
    b"hvc1", b"hev1", b"lhv1", b"av01", b"jpeg", b"grid", b"iden", b"iovl", b"tmap",
];

pub(super) fn en_est_un(o: &[u8]) -> bool {
    let marques = o.get(8..32.min(o.len())).unwrap_or_default();
    o.get(4..8) == Some(b"ftyp") && marques.as_chunks().0.iter().any(|m| MARQUES.contains(&m))
}

/// `None` : elle est abîmée, et l'on ne sait pas où est ce qu'elle dit.
pub(super) fn alleger(o: &[u8]) -> Option<Vec<u8>> {
    let mut sorti = o.to_vec();
    let (mut meta, mut des_octets) = (None, Vec::new());
    for b in boites(o, 0..o.len())? {
        if b.nom == *b"meta" {
            meta = Some(b.corps);
        } else if b.nom == *b"mdat" {
            des_octets.push(b.corps);
        } else if !DU_DESSUS.contains(&&b.nom) {
            sorti[b.place + 4..b.place + 8].copy_from_slice(b"free");
            sorti[b.corps].fill(0);
        }
    }
    // Quatre octets de version, puis d'autres boîtes.
    let meta = meta?;
    let dedans: HashMap<_, _> = boites(o, meta.start.checked_add(4)?..meta.end)?
        .into_iter()
        .map(|b| (b.nom, b.corps))
        .collect();
    let genres = genres(o, dedans.get(b"iinf")?.clone())?;
    let idat = dedans.get(b"idat").cloned().unwrap_or(0..0);
    des_octets.push(idat.clone());
    let mut elements = places(o, dedans.get(b"iloc")?.clone(), &idat)?;
    let genre_de = |id: &usize| genres.get(id).copied().unwrap_or_default();
    elements.retain(|(id, _)| !DES_POINTS.contains(&&genre_de(id)));
    if !la_table_est_honnete(&elements, &des_octets) {
        return None;
    }
    for (id, morceaux) in elements {
        let genre = genre_de(&id);
        let poids: usize = morceaux.iter().map(ExactSizeIterator::len).sum();
        let ancien: Vec<u8> = (morceaux.iter())
            .flat_map(|m| &o[m.clone()])
            .copied()
            .collect();
        let mut neuf = match &genre {
            b"Exif" => l_exif(&ancien).unwrap_or_default(),
            b"mime" => droits(&ancien).unwrap_or_default(),
            _ => Vec::new(),
        };
        if neuf.len() > poids {
            neuf.clear();
        }
        // Un XMP est un texte : des espaces.
        neuf.resize(poids, if genre == *b"mime" { b' ' } else { 0 });
        let mut suite = &neuf[..];
        for m in morceaux {
            let (ici, apres) = suite.split_at(m.len());
            sorti[m].copy_from_slice(ici);
            suite = apres;
        }
    }
    Some(sorti)
}

/// **Une table honnête range chaque élément parmi les octets du fichier**, et jamais deux au même endroit. Sinon, le recouvrir
/// effacerait la table elle-même, ou ce qu'on vient d'écrire.
fn la_table_est_honnete(elements: &[(usize, Vec<Range<usize>>)], dans: &[Range<usize>]) -> bool {
    let tous = elements.iter().flat_map(|(_, m)| m);
    let mut tous: Vec<_> = tous.filter(|m| !m.is_empty()).collect();
    tous.sort_by_key(|m| m.start);
    let ranges = |m: &&Range<usize>| dans.iter().any(|d| d.start <= m.start && m.end <= d.end);
    tous.iter().all(ranges) && tous.windows(2).all(|m| m[0].end <= m[1].start)
}

/// Où commence le TIFF, compté après ces quatre octets ; puis lui.
fn l_exif(o: &[u8]) -> Option<Vec<u8>> {
    let (avant, suite) = o.split_first_chunk::<4>()?;
    let tiff = suite.get(u32::from_be_bytes(*avant) as usize..)?;
    Some([&[0; 4], &exif::alleger(tiff)?[..]].concat())
}

/// Une boîte : son nom, où elle commence, et ce qu'elle porte.
struct Boite {
    nom: [u8; 4],
    place: usize,
    corps: Range<usize>,
}

/// Les boîtes de cette part du fichier. Chacune avance de huit octets au moins.
fn boites(o: &[u8], part: Range<usize>) -> Option<Vec<Boite>> {
    let (mut ici, mut lues) = (part.start, Vec::new());
    while ici < part.end {
        let mut l = Lecteur::nouveau(o, ici..part.end);
        let mut taille = l.nombre(4)?;
        let nom = l.quatre()?;
        if taille == 1 {
            taille = l.nombre(8)?;
        }
        let fin = match taille {
            0 => part.end,
            n => ici.checked_add(n)?,
        };
        if fin < l.ici || fin > part.end {
            return None;
        }
        lues.push(Boite {
            nom,
            place: ici,
            corps: l.ici..fin,
        });
        ici = fin;
    }
    Some(lues)
}

/// Le genre de chaque élément.
fn genres(o: &[u8], iinf: Range<usize>) -> Option<HashMap<usize, [u8; 4]>> {
    let mut l = Lecteur::nouveau(o, iinf.clone());
    // Sa version, trois octets, et combien ils sont : les boîtes le redisent.
    let compte = if l.nombre(1)? == 0 { 2 } else { 4 };
    l.nombre(3)?;
    l.nombre(compte)?;
    let mut genres = HashMap::new();
    for b in boites(o, l.ici..iinf.end)? {
        let mut l = Lecteur::nouveau(o, b.corps);
        let version = l.nombre(1)?;
        if b.nom != *b"infe" || version < 2 {
            return None;
        }
        l.nombre(3)?;
        let id = l.nombre(if version == 2 { 2 } else { 4 })?;
        l.nombre(2)?;
        genres.insert(id, l.quatre()?);
    }
    Some(genres)
}

/// Les morceaux de chaque élément, dans le fichier.
fn places(
    o: &[u8],
    iloc: Range<usize>,
    idat: &Range<usize>,
) -> Option<Vec<(usize, Vec<Range<usize>>)>> {
    let mut l = Lecteur::nouveau(o, iloc);
    let version = l.nombre(1)?;
    l.nombre(3)?;
    let tailles = l.nombre(2)?;
    let taille = |rang: usize| tailles >> (12 - 4 * rang) & 0xF;
    let (de_la_place, de_la_longueur, de_la_base, du_rang) =
        (taille(0), taille(1), taille(2), taille(3));
    let long = if version < 2 { 2 } else { 4 };
    let mut places = Vec::new();
    for _ in 0..l.nombre(long)? {
        let id = l.nombre(long)?;
        let methode = if version == 0 { 0 } else { l.nombre(2)? & 0xF };
        // Compté depuis le fichier, ou depuis sa boîte à elle ; depuis un autre élément, personne ne range un EXIF ainsi.
        let dans = match methode {
            0 => 0..o.len(),
            1 => idat.clone(),
            _ => return None,
        };
        l.nombre(2)?;
        let base = l.nombre(de_la_base)?;
        let mut morceaux = Vec::new();
        for _ in 0..l.nombre(2)? {
            if version > 0 {
                l.nombre(du_rang)?;
            }
            let place = l.nombre(de_la_place)?;
            let longueur = l.nombre(de_la_longueur)?;
            let debut = dans.start.checked_add(base)?.checked_add(place)?;
            let fin = match longueur {
                0 => dans.end,
                n => debut.checked_add(n)?,
            };
            if debut > fin || fin > dans.end {
                return None;
            }
            morceaux.push(debut..fin);
            // Sans place ni longueur, un second morceau ne lirait rien : il ne finirait jamais.
            if de_la_place + de_la_longueur == 0 {
                break;
            }
        }
        places.push((id, morceaux));
    }
    Some(places)
}

/// Lit des nombres à grand bout, l'un après l'autre, sans jamais sortir de sa part.
struct Lecteur<'a> {
    o: &'a [u8],
    ici: usize,
}

impl<'a> Lecteur<'a> {
    fn nouveau(o: &'a [u8], part: Range<usize>) -> Self {
        Self {
            o: &o[..part.end],
            ici: part.start,
        }
    }

    /// Un nombre de tant d'octets ; aucun : zéro.
    fn nombre(&mut self, octets: usize) -> Option<usize> {
        if octets > 8 {
            return None;
        }
        let lus = self.o.get(self.ici..self.ici + octets)?;
        self.ici += octets;
        let n = lus.iter().fold(0u64, |n, o| n << 8 | u64::from(*o));
        usize::try_from(n).ok()
    }

    fn quatre(&mut self) -> Option<[u8; 4]> {
        let lus = self.o.get(self.ici..self.ici + 4)?.try_into().ok()?;
        self.ici += 4;
        Some(lus)
    }
}
