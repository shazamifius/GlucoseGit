//! **Les lettres d'un texte** (fiches 318 à 321) : un texte devient le
//! compte de ses bouts de 3 à 5 lettres, pesés par leur rareté **dans le document** (l'IDF). Sa façon
//! d'écrire est faite de fautes phonétiques (« sa », « ces », « impeut »), auxquelles le modèle de
//! mots est aveugle et des bouts de mots non : sur ses notes, le modèle seul réunit 8 % de paires
//! justes, le mélange avec les lettres 42 % (fiche 318).
//!
//! **Les lettres brutes d'un texte ne dépendent que de lui** ([`comptes`]) : chaque bout est nommé
//! par son empreinte (FNV-1a sur 32 bits), non par un rang lu dans le document ; seul leur poids
//! ([`peser`]) se lit sur le document. Un IDF fixe, lu une fois sur Wikipédia et embarqué, a été
//! essayé et retiré (fiche 321) : il donnait le plus fort poids au vocabulaire propre à ses notes,
//! que Wikipédia ne voit jamais, et le Rand ajusté sur ses notes tombait de 0,117 à 0,024. Les familles
//! dépendent du document de toute façon (le seuil s'y lit) ; ce qui doit rester stable, la teinte, se
//! tire du sens.

use super::familles::Ressemblances;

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

/// **Les lettres brutes d'un texte** : chaque bout et son compte adouci `1 + ln tf`, rangés par
/// empreinte. Rien ne dépend des autres textes.
pub fn comptes(texte: &str) -> Creux {
    let mut v: Creux = Vec::new();
    for b in bouts(texte) {
        match v.last_mut() {
            Some((h, tf)) if *h == b => *tf += 1.0,
            _ => v.push((b, 1.0)),
        }
    }
    v.iter_mut().for_each(|(_, tf)| *tf = 1.0 + tf.ln());
    v
}

/// **Les lettres pesées d'un document** : chaque compte fois l'IDF du bout dans ces textes,
/// `ln((1 + N) / (1 + df)) + 1` (la forme lissée d'usage, scikit-learn), puis chaque vecteur ramené
/// à la longueur 1. Un bout présent partout — une formule que les agents répètent, un mot de tout le
/// tableau — pèse peu.
pub fn peser(comptes: &[Creux]) -> Vec<Creux> {
    let mut tous: Vec<u32> = comptes
        .iter()
        .flat_map(|c| c.iter().map(|&(h, _)| h))
        .collect();
    tous.sort_unstable();
    let mut df: Vec<(u32, u32)> = Vec::new();
    for h in tous {
        match df.last_mut() {
            Some((g, n)) if *g == h => *n += 1,
            _ => df.push((h, 1)),
        }
    }
    let n = comptes.len() as f32;
    let idf = |h: u32| {
        let d = df
            .binary_search_by_key(&h, |&(g, _)| g)
            .map_or(0, |k| df[k].1);
        ((1.0 + n) / (1.0 + d as f32)).ln() + 1.0
    };
    comptes
        .iter()
        .map(|c| {
            let mut v: Creux = c.iter().map(|&(h, tf)| (h, tf * idf(h))).collect();
            let norme = v.iter().map(|(_, x)| x * x).sum::<f32>().sqrt();
            v.iter_mut()
                .for_each(|(_, x)| *x /= norme.max(f32::MIN_POSITIVE));
            v
        })
        .collect()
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
    let index = Partages::de(lettres);
    let mut communs = vec![0.0; sens.len()];
    let mut ligne = usize::MAX;
    Ressemblances::par(sens.len(), |i, j| {
        if i != ligne {
            index.cosinus_de(i, &mut communs);
            ligne = i;
        }
        0.5 * (super::ressemblance(&sens[i], &sens[j]) + communs[j])
    })
}

/// **Qui porte chaque bout** (🐞 547) : les textes d'un document, retrouvés par leurs bouts.
///
/// Comparer deux textes en suivant leurs deux listes lisait surtout ce qu'ils n'ont pas en commun, une fois par paire : 2 000
/// textes demandaient une demi-minute. D'ici, un texte ne rencontre que ceux qui partagent un de ses bouts. Les mêmes produits
/// s'ajoutent dans le même ordre : c'est [`cosinus`], au bit près.
struct Partages {
    /// Chaque porteur d'un bout et son poids, bout après bout, les textes dans leur ordre.
    porteurs: Vec<(u32, f32)>,
    /// Pour chaque texte, bout après bout : son poids, et où sont les porteurs qui le suivent.
    suivants: Vec<Vec<(f32, std::ops::Range<usize>)>>,
}

impl Partages {
    fn de(lettres: &[Creux]) -> Self {
        let mut tous: Vec<(u32, u32, f32)> = (0u32..)
            .zip(lettres)
            .flat_map(|(texte, l)| l.iter().map(move |&(bout, poids)| (bout, texte, poids)))
            .collect();
        tous.sort_unstable_by_key(|&(bout, texte, _)| (bout, texte));
        let mut suivants: Vec<_> = lettres
            .iter()
            .map(|l| Vec::with_capacity(l.len()))
            .collect();
        let mut debut = 0;
        for meme in tous.chunk_by(|a, b| a.0 == b.0) {
            let fin = debut + meme.len();
            for (rang, &(_, texte, poids)) in meme.iter().enumerate() {
                suivants[texte as usize].push((poids, debut + rang + 1..fin));
            }
            debut = fin;
        }
        Self {
            porteurs: tous.into_iter().map(|(_, t, p)| (t, p)).collect(),
            suivants,
        }
    }

    /// Le cosinus de ce texte avec chacun de ceux qui le suivent.
    fn cosinus_de(&self, texte: usize, communs: &mut [f32]) {
        communs.fill(0.0);
        for (poids, ou) in &self.suivants[texte] {
            for &(autre, le_sien) in &self.porteurs[ou.clone()] {
                communs[autre as usize] += poids * le_sien;
            }
        }
    }
}

#[cfg(test)]
mod tests;
