//! **Les lettres d'un texte** (fiches 318 et 319 ; le chef, 10/12 23 h 59) : un texte devient le
//! compte de ses bouts de 3 à 5 lettres, pesés par un IDF **fixe**, lu une fois sur un corpus varié et
//! embarqué. Sa façon d'écrire est faite de fautes phonétiques (« sa », « ces », « impeut »), auxquelles
//! le modèle de mots est aveugle et des bouts de mots non : sur ses notes, le modèle seul réunit 8 % de
//! paires justes, le mélange avec les lettres 42 % (fiche 318).
//!
//! **Le vecteur d'un texte ne dépend que de lui** : chaque bout est nommé par son empreinte (FNV-1a
//! sur 32 bits), non par un rang lu dans le document, et l'IDF ne bouge pas quand un texte s'ajoute
//! (fiche 319 : l'IDF du document ne gagnait rien). C'est la base d'une teinte stable.
//!
//! La table de l'IDF (`donnees/lettres-idf.bin`, ~430 Ko) : `GIDF`, le nombre de textes du corpus et
//! le nombre de bouts (`u32` chacun, petit-boutistes), puis les empreintes rangées (`u32`), puis le
//! nombre de textes où chacune paraît (`u16`). Elle se refait par le banc (`outils/sens/banc.sh`,
//! l'épreuve ignorée `lettres_idf_se_refait`) ; sa provenance : `donnees/LISEZ-MOI.md`.

use super::familles::Ressemblances;
use std::sync::OnceLock;

/// La table de l'IDF que Glucose embarque.
pub static TABLE: &[u8] = include_bytes!("../../donnees/lettres-idf.bin");

/// Un vecteur creux : (empreinte du bout, poids), rangé par empreinte, de longueur 1.
pub type Creux = Vec<(u32, f32)>;

/// L'empreinte FNV-1a d'un bout de texte.
fn empreinte(octets: &[u8]) -> u32 {
    octets.iter().fold(0x811c_9dc5u32, |h, &o| {
        (h ^ u32::from(o)).wrapping_mul(0x0100_0193)
    })
}

/// **Les bouts d'un texte**, rangés (un bout répété l'est autant de fois) : ses fenêtres de 3 à 5
/// lettres, en minuscules, les blancs réduits à un seul, une espace à chaque bout (la frontière d'un
/// mot compte).
pub fn bouts(texte: &str) -> Vec<u32> {
    let mut propre = String::with_capacity(texte.len() + 2);
    propre.push(' ');
    for mot in texte.split_whitespace() {
        propre.extend(mot.chars().flat_map(char::to_lowercase));
        propre.push(' ');
    }
    let bords: Vec<usize> = (propre.char_indices().map(|(k, _)| k))
        .chain(std::iter::once(propre.len()))
        .collect();
    let lettres = bords.len() - 1;
    let mut tous: Vec<u32> = (3..=5)
        .flat_map(|n| (0..(lettres + 1).saturating_sub(n)).map(move |i| (i, n)))
        .map(|(i, n)| empreinte(&propre.as_bytes()[bords[i]..bords[i + n]]))
        .collect();
    tous.sort_unstable();
    tous
}

/// **L'IDF d'un corpus** : `ln((1 + N) / (1 + df)) + 1`, la forme lissée d'usage (scikit-learn) ;
/// un bout que le corpus n'a pas vu prend le poids le plus fort.
pub struct Idf {
    textes: u32,
    /// (empreinte, nombre de textes où elle paraît), rangé par empreinte.
    table: Vec<(u32, u16)>,
}

impl Idf {
    /// L'IDF lu sur ces textes (pour refaire la table, et pour le banc).
    pub fn de(textes: &[&str]) -> Self {
        let mut tous: Vec<u32> = textes
            .iter()
            .flat_map(|t| {
                let mut b = bouts(t);
                b.dedup();
                b
            })
            .collect();
        tous.sort_unstable();
        let mut table: Vec<(u32, u16)> = Vec::new();
        for h in tous {
            match table.last_mut() {
                Some((g, df)) if *g == h => *df = df.saturating_add(1),
                _ => table.push((h, 1)),
            }
        }
        Idf {
            textes: textes.len() as u32,
            table,
        }
    }

    /// **L'IDF embarqué**, lu une seule fois — ou rien si la table ne se lit pas, ce qu'une épreuve
    /// interdit.
    pub fn embarque() -> Option<&'static Idf> {
        static LU: OnceLock<Option<Idf>> = OnceLock::new();
        LU.get_or_init(|| Idf::lire(TABLE)).as_ref()
    }

    /// La table en octets (le format est dit en tête du module).
    pub fn en_octets(&self) -> Vec<u8> {
        let mut o = b"GIDF".to_vec();
        o.extend(self.textes.to_le_bytes());
        o.extend((self.table.len() as u32).to_le_bytes());
        self.table
            .iter()
            .for_each(|(h, _)| o.extend(h.to_le_bytes()));
        self.table
            .iter()
            .for_each(|(_, d)| o.extend(d.to_le_bytes()));
        o
    }

    /// La table lue de ses octets ; rien si elle est tronquée ou mal rangée.
    pub fn lire(o: &[u8]) -> Option<Self> {
        let mot = |k: usize| Some(u32::from_le_bytes(o.get(k..k + 4)?.try_into().ok()?));
        let (textes, n) = (mot(4)?, mot(8)? as usize);
        if o.get(..4)? != b"GIDF" || o.len() != 12 + 6 * n {
            return None;
        }
        let table: Vec<(u32, u16)> = (0..n)
            .map(|k| {
                let df = &o[12 + 4 * n + 2 * k..][..2];
                (
                    mot(12 + 4 * k).unwrap_or(0),
                    u16::from_le_bytes([df[0], df[1]]),
                )
            })
            .collect();
        table
            .windows(2)
            .all(|w| w[0].0 < w[1].0)
            .then_some(Idf { textes, table })
    }

    /// Le poids d'un bout.
    pub fn poids(&self, bout: u32) -> f32 {
        let df = self
            .table
            .binary_search_by_key(&bout, |&(h, _)| h)
            .map_or(0, |k| self.table[k].1);
        ((1.0 + self.textes as f32) / (1.0 + f32::from(df))).ln() + 1.0
    }
}

/// **Les lettres d'un texte** : chaque bout pesé `(1 + ln tf) × idf` (les comptes adoucis), puis le
/// vecteur ramené à la longueur 1. Rien ne dépend des autres textes.
pub fn lettres(texte: &str, idf: &Idf) -> Creux {
    let mut v: Creux = Vec::new();
    for b in bouts(texte) {
        match v.last_mut() {
            Some((h, tf)) if *h == b => *tf += 1.0,
            _ => v.push((b, 1.0)),
        }
    }
    v.iter_mut()
        .for_each(|(h, tf)| *tf = (1.0 + tf.ln()) * idf.poids(*h));
    let norme = v.iter().map(|(_, x)| x * x).sum::<f32>().sqrt();
    v.iter_mut()
        .for_each(|(_, x)| *x /= norme.max(f32::MIN_POSITIVE));
    v
}

/// Le cosinus de deux vecteurs creux de longueur 1.
pub fn cosinus(a: &[(u32, f32)], b: &[(u32, f32)]) -> f32 {
    let (mut i, mut j, mut s) = (0, 0, 0.0);
    while i < a.len() && j < b.len() {
        match a[i].0.cmp(&b[j].0) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                s += a[i].1 * b[j].1;
                i += 1;
                j += 1;
            }
        }
    }
    s
}

/// **Les ressemblances du mélange** (fiche 318) : la moyenne du cosinus des sens et de celui des
/// lettres — ce que donnerait la mise bout à bout des deux vecteurs.
pub fn ressemblances(sens: &[Vec<f32>], lettres: &[Creux]) -> Ressemblances {
    Ressemblances::par(sens.len(), |i, j| {
        0.5 * (super::ressemblance(&sens[i], &sens[j]) + cosinus(&lettres[i], &lettres[j]))
    })
}

#[cfg(test)]
mod tests;
