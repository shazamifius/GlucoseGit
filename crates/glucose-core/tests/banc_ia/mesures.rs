//! **Les mesures du banc** : la V-measure, la précision et le rappel des paires, les k-moyennes.

use glucose_core::hasard::Hasard;
use std::collections::HashMap;

fn entropie<'a>(comptes: impl Iterator<Item = &'a usize>, n: f64) -> f64 {
    comptes
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / n;
            -p * p.ln()
        })
        .sum()
}

/// **La V-measure** (Rosenberg et Hirschberg, 2007) : la moyenne harmonique de l'homogénéité (une
/// grappe ne tient qu'un groupe) et de la complétude (un groupe tient dans une grappe).
pub fn v_measure(groupes: &[usize], grappes: &[usize]) -> f64 {
    let n = groupes.len() as f64;
    let mut table: HashMap<(usize, usize), usize> = HashMap::new();
    let mut par_groupe: HashMap<usize, usize> = HashMap::new();
    let mut par_grappe: HashMap<usize, usize> = HashMap::new();
    for (&g, &k) in groupes.iter().zip(grappes) {
        *table.entry((g, k)).or_insert(0) += 1;
        *par_groupe.entry(g).or_insert(0) += 1;
        *par_grappe.entry(k).or_insert(0) += 1;
    }
    let (h_g, h_k) = (
        entropie(par_groupe.values(), n),
        entropie(par_grappe.values(), n),
    );
    let mut h_g_sachant_k = 0.0;
    let mut h_k_sachant_g = 0.0;
    for (&(g, k), &c) in &table {
        let p = c as f64 / n;
        h_g_sachant_k -= p * (c as f64 / par_grappe[&k] as f64).ln();
        h_k_sachant_g -= p * (c as f64 / par_groupe[&g] as f64).ln();
    }
    let homogeneite = if h_g == 0.0 {
        1.0
    } else {
        1.0 - h_g_sachant_k / h_g
    };
    let completude = if h_k == 0.0 {
        1.0
    } else {
        1.0 - h_k_sachant_g / h_k
    };
    if homogeneite + completude == 0.0 {
        0.0
    } else {
        2.0 * homogeneite * completude / (homogeneite + completude)
    }
}

/// **Précision et rappel des paires** : les paires qu'une famille réunit (un texte sans famille n'en
/// réunit aucune), contre celles d'un même groupe. Rend la précision sans les paires ambiguës (deux
/// groupes différents, que joint seulement un « va aussi avec »), la précision qui les compte
/// fausses, et le rappel. La précision manque quand aucune famille n'existe.
pub fn precision_rappel(
    groupes: &[usize],
    aussi: &[Vec<usize>],
    famille: &[Option<usize>],
) -> (Option<f64>, Option<f64>, f64) {
    let mut membres: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut par_groupe: HashMap<usize, u64> = HashMap::new();
    for (i, f) in famille.iter().enumerate() {
        *par_groupe.entry(groupes[i]).or_insert(0) += 1;
        if let Some(f) = f {
            membres.entry(*f).or_default().push(i);
        }
    }
    let joints = |i: usize, j: usize| {
        let de = |t: usize| std::iter::once(groupes[t]).chain(aussi[t].iter().copied());
        de(i).any(|g| de(j).any(|h| g == h))
    };
    let (mut justes, mut ambigues, mut reunies) = (0u64, 0u64, 0u64);
    for m in membres.values() {
        for (a, &i) in m.iter().enumerate() {
            for &j in &m[a + 1..] {
                reunies += 1;
                if groupes[i] == groupes[j] {
                    justes += 1;
                } else if joints(i, j) {
                    ambigues += 1;
                }
            }
        }
    }
    let attendues: u64 = par_groupe
        .values()
        .map(|&c| c * c.saturating_sub(1) / 2)
        .sum();
    let part = |a: u64, b: u64| (b > 0).then_some(a as f64 / b as f64);
    (
        part(justes, reunies - ambigues),
        part(justes, reunies),
        justes as f64 / attendues.max(1) as f64,
    )
}

fn distance2(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum()
}

fn plus_proche(v: &[f32], centres: &[Vec<f32>]) -> (usize, f32) {
    centres
        .iter()
        .enumerate()
        .map(|(c, centre)| (c, distance2(v, centre)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((0, 0.0))
}

/// Le départ de k-means++ : chaque centre tiré avec une chance qui croît comme le carré de sa
/// distance aux centres déjà pris.
fn departs(sens: &[Vec<f32>], k: usize, hasard: &mut Hasard) -> Vec<Vec<f32>> {
    let mut centres = vec![sens[hasard.sous(sens.len())].clone()];
    while centres.len() < k {
        let poids: Vec<f64> = sens
            .iter()
            .map(|v| plus_proche(v, &centres).1 as f64)
            .collect();
        let mut tir = hasard.reel() * poids.iter().sum::<f64>();
        let choisi = poids.iter().position(|&p| {
            tir -= p;
            tir <= 0.0
        });
        centres.push(sens[choisi.unwrap_or(sens.len() - 1)].clone());
    }
    centres
}

/// **Les k-moyennes** (Lloyd, départ k-means++), d'une graine : la grappe de chaque texte.
pub fn k_moyennes(sens: &[Vec<f32>], k: usize, graine: u64) -> Vec<usize> {
    let mut centres = departs(sens, k, &mut Hasard::de(graine));
    let mut grappes = vec![usize::MAX; sens.len()];
    for _ in 0..300 {
        let neuves: Vec<usize> = sens.iter().map(|v| plus_proche(v, &centres).0).collect();
        if neuves == grappes {
            break;
        }
        grappes = neuves;
        let mut sommes = vec![(vec![0.0f32; sens[0].len()], 0usize); k];
        for (v, &g) in sens.iter().zip(&grappes) {
            sommes[g].1 += 1;
            sommes[g].0.iter_mut().zip(v).for_each(|(s, x)| *s += x);
        }
        for (centre, (somme, nombre)) in centres.iter_mut().zip(sommes) {
            if nombre > 0 {
                *centre = somme.into_iter().map(|s| s / nombre as f32).collect();
            }
        }
    }
    grappes
}

/// **L'indice de Rand ajusté** (Hubert et Arabie, 1985) : l'accord des paires, corrigé de ce que
/// le hasard donnerait — 0 pour une partition au hasard ou pour « chacun seul », 1 pour l'identique.
/// La V-measure, elle, récompense les petites grappes : « chacun seul » y vaut déjà beaucoup.
pub fn rand_ajuste(groupes: &[usize], grappes: &[usize]) -> f64 {
    let paires = |c: usize| (c * c.saturating_sub(1) / 2) as f64;
    let mut table: HashMap<(usize, usize), usize> = HashMap::new();
    let mut par_groupe: HashMap<usize, usize> = HashMap::new();
    let mut par_grappe: HashMap<usize, usize> = HashMap::new();
    for (&g, &k) in groupes.iter().zip(grappes) {
        *table.entry((g, k)).or_insert(0) += 1;
        *par_groupe.entry(g).or_insert(0) += 1;
        *par_grappe.entry(k).or_insert(0) += 1;
    }
    let indice: f64 = table.values().map(|&c| paires(c)).sum();
    let a: f64 = par_groupe.values().map(|&c| paires(c)).sum();
    let b: f64 = par_grappe.values().map(|&c| paires(c)).sum();
    let attendu = a * b / paires(groupes.len()).max(1.0);
    let plafond = 0.5 * (a + b);
    if plafond == attendu {
        0.0
    } else {
        (indice - attendu) / (plafond - attendu)
    }
}

/// **Le plus proche voisin juste** : la part des textes dont le plus proche parent est du même
/// groupe — ce que le modèle vaut sans aucun seuil. Une paire ambiguë (deux groupes que joint
/// seulement un « va aussi avec ») n'est comptée ni juste ni fausse.
pub fn plus_proche_juste(
    groupes: &[usize],
    aussi: &[Vec<usize>],
    parent: &[Option<usize>],
) -> Option<f64> {
    let (mut justes, mut comptes) = (0u32, 0u32);
    for (i, p) in parent.iter().enumerate() {
        let Some(j) = *p else { continue };
        let joints = aussi[i].contains(&groupes[j])
            || aussi[j].contains(&groupes[i])
            || aussi[i].iter().any(|g| aussi[j].contains(g));
        if groupes[i] == groupes[j] {
            justes += 1;
            comptes += 1;
        } else if !joints {
            comptes += 1;
        }
    }
    (comptes > 0).then(|| f64::from(justes) / f64::from(comptes))
}

/// **L'AUC d'une sûreté** contre « le plus proche voisin est juste » (🐞 95 : une sûreté qui dit
/// quelque chose) : la chance qu'un texte au voisin juste soit plus sûr qu'un texte au voisin faux,
/// une égalité comptant ½ (Mann-Whitney). 0,5 : la sûreté ne dit rien ; 1 : elle trie parfaitement.
/// Les voisins ambigus sont écartés ; elle manque s'il n'y a pas des deux.
pub fn auc_surete(
    groupes: &[usize],
    aussi: &[Vec<usize>],
    voisin: &[Option<usize>],
    surete: &[f32],
) -> Option<f64> {
    let (mut justes, mut fausses) = (Vec::new(), Vec::new());
    for (i, v) in voisin.iter().enumerate() {
        let Some(j) = *v else { continue };
        let joints = aussi[i].contains(&groupes[j])
            || aussi[j].contains(&groupes[i])
            || aussi[i].iter().any(|g| aussi[j].contains(g));
        if groupes[i] == groupes[j] {
            justes.push(surete[i]);
        } else if !joints {
            fausses.push(surete[i]);
        }
    }
    if justes.is_empty() || fausses.is_empty() {
        return None;
    }
    let gagne: f64 = justes
        .iter()
        .flat_map(|a| fausses.iter().map(move |b| (a, b)))
        .map(|(a, b)| match a.total_cmp(b) {
            std::cmp::Ordering::Greater => 1.0,
            std::cmp::Ordering::Equal => 0.5,
            std::cmp::Ordering::Less => 0.0,
        })
        .sum();
    Some(gagne / (justes.len() * fausses.len()) as f64)
}
