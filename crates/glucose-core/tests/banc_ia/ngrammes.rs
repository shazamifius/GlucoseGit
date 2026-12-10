//! **Les n-grammes de lettres** (fiche 318) : un texte devient le compte de ses bouts de 3 à 5
//! lettres, pesés par TF-IDF sur le document lui-même — sans aucun modèle. Sa façon d'écrire (« sa »,
//! « ces », « impeut ») est faite de fautes phonétiques, auxquelles un modèle de mots est aveugle et
//! des bouts de mots non.

use std::collections::HashMap;

/// Un vecteur creux : (rang du n-gramme, poids), rangé par rang, de longueur 1.
pub type Creux = Vec<(u32, f32)>;

/// Les n-grammes de 3 à 5 lettres d'un texte, en minuscules, les blancs réduits à un seul, une
/// espace à chaque bout (la frontière d'un mot compte).
fn ngrammes(texte: &str) -> Vec<String> {
    let propre = format!(
        " {} ",
        texte
            .to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    );
    let lettres: Vec<char> = propre.chars().collect();
    (3..=5)
        .flat_map(|n| {
            lettres
                .windows(n)
                .map(|w| w.iter().collect::<String>())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// **L'IDF** d'un corpus : `ln((1 + N) / (1 + df)) + 1`, la forme lissée d'usage (scikit-learn) ;
/// un n-gramme que le corpus n'a pas vu prend le poids le plus fort.
pub struct Idf {
    n: f32,
    df: HashMap<String, u32>,
}

impl Idf {
    pub fn de(textes: &[&str]) -> Self {
        let mut df = HashMap::new();
        for t in textes {
            let mut vus: Vec<String> = ngrammes(t);
            vus.sort_unstable();
            vus.dedup();
            vus.into_iter().for_each(|g| *df.entry(g).or_insert(0) += 1);
        }
        Idf {
            n: textes.len() as f32,
            df,
        }
    }

    fn poids(&self, g: &str) -> f32 {
        ((1.0 + self.n) / (1.0 + *self.df.get(g).unwrap_or(&0) as f32)).ln() + 1.0
    }
}

/// **Le poids des n-grammes** (le chef, 10/12 22 h 17) : l'IDF lu sur le document (qu'un texte
/// ajouté change), aucun IDF, ou un IDF fixe, lu une fois sur un corpus varié et embarqué.
pub enum Poids<'a> {
    Document,
    Sans,
    Fixe(&'a Idf),
}

/// **Les n-grammes pesés** : `(1 + ln tf)` (les comptes adoucis, `sublinear_tf`), fois l'IDF choisi,
/// puis ramenés à la longueur 1.
pub fn peser(textes: &[&str], poids: Poids) -> Vec<Creux> {
    let du_document;
    let idf = match poids {
        Poids::Document => {
            du_document = Idf::de(textes);
            Some(&du_document)
        }
        Poids::Sans => None,
        Poids::Fixe(idf) => Some(idf),
    };
    let mut rangs: HashMap<String, u32> = HashMap::new();
    textes
        .iter()
        .map(|t| {
            let mut c: HashMap<String, u32> = HashMap::new();
            ngrammes(t)
                .into_iter()
                .for_each(|g| *c.entry(g).or_insert(0) += 1);
            let mut v: Creux = c
                .into_iter()
                .map(|(g, tf)| {
                    let w = (1.0 + (tf as f32).ln()) * idf.map_or(1.0, |i| i.poids(&g));
                    let suivant = rangs.len() as u32;
                    (*rangs.entry(g).or_insert(suivant), w)
                })
                .collect();
            v.sort_unstable_by_key(|&(g, _)| g);
            let norme = v.iter().map(|(_, x)| x * x).sum::<f32>().sqrt();
            v.iter_mut()
                .for_each(|(_, x)| *x /= norme.max(f32::MIN_POSITIVE));
            v
        })
        .collect()
}

/// Le TF-IDF lu sur le document lui-même (fiche 318).
pub fn tfidf(textes: &[&str]) -> Vec<Creux> {
    peser(textes, Poids::Document)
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
