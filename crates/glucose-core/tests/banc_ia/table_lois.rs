//! **Le tableau des lois** (le chef, 10/12 22 h 17 ; fiche 319) : sur les ressemblances du mélange
//! retenu (le modèle embarqué et les n-grammes de lettres, moyenne des cosinus), chaque loi de
//! parenté, sa sûreté jugée par l'AUC ; puis le poids des n-grammes (IDF du document, aucun, fixe).

use super::lois::{finch, hdbscan, plus_proches, voisins_mutuels, voisins_partages, Loi};
use super::mesures::{auc_surete, plus_proche_juste, precision_rappel, rand_ajuste};
use super::ngrammes::{cosinus, peser, Idf, Poids};
use crate::Plonge;
use glucose_core::sens::familles::{self, Ressemblances};
use glucose_core::sens::ressemblance;
use std::time::Instant;

/// Les ressemblances du mélange, pour un poids des n-grammes.
fn melange(p: &Plonge, poids: Poids) -> Ressemblances {
    let textes: Vec<&str> = p.rangs.iter().map(|&r| p.jeu.textes[r].as_str()).collect();
    let creux = peser(&textes, poids);
    Ressemblances::par(p.sens.len(), |i, j| {
        0.5 * (ressemblance(&p.sens[i], &p.sens[j]) + cosinus(&creux[i], &creux[j]))
    })
}

/// Les groupes et les ambiguïtés du jeu, aux rangs plongés.
fn verite(p: &Plonge) -> (Vec<usize>, Vec<Vec<usize>>) {
    (
        p.rangs.iter().map(|&r| p.jeu.groupes[r]).collect(),
        p.rangs.iter().map(|&r| p.jeu.aussi[r].clone()).collect(),
    )
}

/// Chaque loi : son nom, et ce qu'elle tire des ressemblances.
type UneLoi = (&'static str, fn(&Plonge, &Ressemblances) -> Loi);

fn aujourdhui(p: &Plonge, s: &Ressemblances) -> Loi {
    let n = p.sens.len();
    let copie = Ressemblances::par(n, |i, j| s.de_paire(i, j));
    let parente = familles::parente_selon(&p.sens, copie, None);
    Loi {
        famille: parente.famille,
        surete: parente.surete,
    }
}

pub const LOIS: [UneLoi; 6] = [
    ("aujourd'hui (seuil lu sur le document)", aujourdhui),
    ("(a) voisins mutuels", |p, s| {
        voisins_mutuels(s, p.sens.len())
    }),
    ("FINCH, 1re partition", |p, s| finch(s, p.sens.len(), 1)),
    ("FINCH, 2e partition", |p, s| finch(s, p.sens.len(), 2)),
    ("(b) voisins partagés, k = ⌈√n⌉", |p, s| {
        voisins_partages(s, p.sens.len())
    }),
    ("(c) HDBSCAN, familles ≥ 2", |p, s| {
        hdbscan(s, p.sens.len())
    }),
];

/// Ce qu'une loi vaut sur un jeu : familles, sans famille, précision et rappel des paires, Rand
/// ajusté, l'AUC de sa sûreté, la part de sûreté non nulle, et son temps.
fn mesurer(p: &Plonge, s: &Ressemblances, voisin: &[Option<usize>], loi: &UneLoi) -> String {
    let (groupes, aussi) = verite(p);
    let n = groupes.len();
    let debut = Instant::now();
    let l = (loi.1)(p, s);
    let ms = debut.elapsed().as_secs_f64() * 1000.0;
    let familles = l.famille.iter().flatten().max().map_or(0, |m| m + 1);
    let seuls = l.famille.iter().filter(|f| f.is_none()).count();
    let (precision, _, rappel) = precision_rappel(&groupes, &aussi, &l.famille);
    let grappes: Vec<usize> = (0..n).map(|i| l.famille[i].unwrap_or(n + i)).collect();
    let non_nulle = l.surete.iter().filter(|&&x| x > 0.0).count();
    let pourcent = |x: Option<f64>| x.map_or("—".into(), |x| format!("{:.0} %", 100.0 * x));
    let auc = auc_surete(&groupes, &aussi, voisin, &l.surete);
    format!(
        "| {} | {} | {familles} | {:.0} % | {} | {:.0} % | {:.3} | {} | {:.0} % | {ms:.0} ms |",
        loi.0,
        p.jeu.nom,
        100.0 * seuls as f64 / n.max(1) as f64,
        pourcent(precision),
        100.0 * rappel,
        rand_ajuste(&groupes, &grappes),
        auc.map_or("—".into(), |a| format!("{a:.2}")),
        100.0 * non_nulle as f64 / n.max(1) as f64,
    )
}

/// **Le tableau des lois** sur un jeu, le mélange pesé par l'IDF du document (celui de la fiche 318).
pub fn lignes_des_lois(p: &Plonge) -> Vec<String> {
    let s = melange(p, Poids::Document);
    let voisin = plus_proches(&s, p.sens.len());
    LOIS.iter()
        .map(|loi| mesurer(p, &s, &voisin, loi))
        .collect()
}

/// **Le poids des n-grammes** sur un jeu : pour chaque poids, le plus proche voisin juste des
/// lettres seules et du mélange, et le Rand ajusté de chaque loi de rang sur le mélange.
pub fn lignes_des_poids(p: &Plonge, fixe: &Idf) -> Vec<String> {
    let (groupes, aussi) = verite(p);
    let n = groupes.len();
    let textes: Vec<&str> = p.rangs.iter().map(|&r| p.jeu.textes[r].as_str()).collect();
    let poids = || {
        [
            ("du document", Poids::Document),
            ("aucun", Poids::Sans),
            ("fixe (Wikipédia)", Poids::Fixe(fixe)),
        ]
    };
    let lettres_seules: Vec<Option<f64>> = poids()
        .into_iter()
        .map(|(_, w)| {
            let creux = peser(&textes, w);
            let s = Ressemblances::par(n, |i, j| cosinus(&creux[i], &creux[j]));
            plus_proche_juste(&groupes, &aussi, &plus_proches(&s, n))
        })
        .collect();
    let pourcent = |x: Option<f64>| x.map_or("—".into(), |x| format!("{:.0} %", 100.0 * x));
    poids()
        .into_iter()
        .zip(lettres_seules)
        .map(|((nom, w), seules)| {
            let s = melange(p, w);
            let voisin = plus_proches(&s, n);
            let rands: Vec<String> = LOIS[1..]
                .iter()
                .map(|loi| {
                    let l = (loi.1)(p, &s);
                    let grappes: Vec<usize> =
                        (0..n).map(|i| l.famille[i].unwrap_or(n + i)).collect();
                    format!("{:.3}", rand_ajuste(&groupes, &grappes))
                })
                .collect();
            format!(
                "| {} | {nom} | {} | {} | {} |",
                p.jeu.nom,
                pourcent(seules),
                pourcent(plus_proche_juste(&groupes, &aussi, &voisin)),
                rands.join(" | ")
            )
        })
        .collect()
}
