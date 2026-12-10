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

/// **Le TF-IDF des n-grammes** d'un document : `(1 + ln tf) × (ln((1 + N) / (1 + df)) + 1)`, la
/// forme lissée d'usage (scikit-learn, `sublinear_tf`), puis ramené à la longueur 1.
pub fn tfidf(textes: &[&str]) -> Vec<Creux> {
    let mut rangs: HashMap<String, u32> = HashMap::new();
    let comptes: Vec<HashMap<u32, u32>> = textes
        .iter()
        .map(|t| {
            let mut c = HashMap::new();
            for g in ngrammes(t) {
                let suivant = rangs.len() as u32;
                *c.entry(*rangs.entry(g).or_insert(suivant)).or_insert(0) += 1;
            }
            c
        })
        .collect();
    let mut df: HashMap<u32, u32> = HashMap::new();
    comptes
        .iter()
        .flat_map(|c| c.keys())
        .for_each(|&g| *df.entry(g).or_insert(0) += 1);
    let n = textes.len() as f32;
    comptes
        .into_iter()
        .map(|c| {
            let mut v: Creux = c
                .into_iter()
                .map(|(g, tf)| {
                    (
                        g,
                        (1.0 + (tf as f32).ln()) * (((1.0 + n) / (1.0 + df[&g] as f32)).ln() + 1.0),
                    )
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
