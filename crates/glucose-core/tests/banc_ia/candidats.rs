//! **Les candidats** (le chef, 10/12 22 h 06 ; fiche 318) : chacun donne les ressemblances des textes
//! d'un jeu, sa taille sur le disque et son temps pour 1 000 textes ; la même loi (celle
//! d'aujourd'hui) en tire les familles.

use super::mesures::{plus_proche_juste, precision_rappel, rand_ajuste};
use super::ngrammes::{cosinus, tfidf};
use crate::Plonge;
use glucose_core::sens::familles::{self, Parente, Ressemblances};
use glucose_core::sens::{lettres, ressemblance, Sens};
use std::time::Instant;

/// Les vecteurs qu'un candidat hors du noyau a écrits (`outils/sens/banc_vecteurs.py`) pour ce jeu,
/// pris aux rangs du jeu plongé, et ses millisecondes pour tout le jeu.
fn vecteurs(candidat: &str, fichier: &str, p: &Plonge) -> Option<(Vec<Vec<f32>>, f64)> {
    let dossier = std::path::PathBuf::from(std::env::var("HOME").ok()?)
        .join(".cache/glucose-banc/vecteurs")
        .join(candidat);
    let octets = std::fs::read(dossier.join(format!("{fichier}.vec"))).ok()?;
    let mot = |k: usize| u32::from_le_bytes(octets[k..k + 4].try_into().unwrap()) as usize;
    let (n, d) = (mot(4), mot(8));
    if &octets[..4] != b"GVEC" || n != p.jeu.textes.len() || octets.len() != 12 + 4 * n * d {
        return None;
    }
    let ligne = |r: usize| -> Vec<f32> {
        (0..d)
            .map(|k| f32::from_le_bytes(octets[12 + 4 * (r * d + k)..][..4].try_into().unwrap()))
            .collect()
    };
    let secondes: f64 = std::fs::read_to_string(dossier.join(format!("{fichier}.temps")))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some((
        p.rangs.iter().map(|&r| ligne(r)).collect(),
        secondes * 1000.0,
    ))
}

/// La ligne d'un candidat sur un jeu.
fn ligne(p: &Plonge, nom: &str, taille: &str, ms: Option<f64>, s: Ressemblances) -> String {
    let groupes: Vec<usize> = p.rangs.iter().map(|&r| p.jeu.groupes[r]).collect();
    let aussi: Vec<Vec<usize>> = p.rangs.iter().map(|&r| p.jeu.aussi[r].clone()).collect();
    let parente: Parente = familles::parente_selon(&p.sens, s, None);
    let n = groupes.len();
    let seuls = parente.famille.iter().filter(|f| f.is_none()).count();
    let (precision, _, rappel) = precision_rappel(&groupes, &aussi, &parente.famille);
    let grappes: Vec<usize> = (0..n)
        .map(|i| parente.famille[i].unwrap_or(n + i))
        .collect();
    let pourcent = |x: Option<f64>| x.map_or("—".to_string(), |x| format!("{:.0} %", 100.0 * x));
    let temps = ms.map_or("—".to_string(), |ms| {
        format!("{:.0} ms", ms * 1000.0 / n.max(1) as f64)
    });
    format!(
        "| {nom} | {} | {taille} | {temps} | {} | {:.0} % | {} | {:.0} % | {:.3} |",
        p.jeu.nom,
        pourcent(plus_proche_juste(&groupes, &aussi, &parente.parent)),
        100.0 * seuls as f64 / n.max(1) as f64,
        pourcent(precision),
        100.0 * rappel,
        rand_ajuste(&groupes, &grappes),
    )
}

/// **Les lignes des candidats** sur un jeu plongé par le modèle embarqué.
pub fn lignes(p: &Plonge, modele: &Sens, fichier: &str) -> Vec<String> {
    let n = p.sens.len();
    let textes: Vec<&str> = p.rangs.iter().map(|&r| p.jeu.textes[r].as_str()).collect();
    let debut = Instant::now();
    let _: Vec<_> = textes.iter().map(|t| modele.plonger(t)).collect();
    let ms_embarque = debut.elapsed().as_secs_f64() * 1000.0;
    let debut = Instant::now();
    let creux = tfidf(&textes);
    let ms_lettres = debut.elapsed().as_secs_f64() * 1000.0;
    let lettres = |i: usize, j: usize| cosinus(&creux[i], &creux[j]);
    let embarque = |i: usize, j: usize| ressemblance(&p.sens[i], &p.sens[j]);
    let mut out = vec![
        ligne(
            p,
            "embarqué (statique, 128 d)",
            "15 Mo",
            Some(ms_embarque),
            Ressemblances::de(&p.sens),
        ),
        ligne(
            p,
            "n-grammes de lettres (3 à 5)",
            "0",
            Some(ms_lettres),
            Ressemblances::par(n, lettres),
        ),
        ligne(
            p,
            "mélange embarqué + lettres",
            "15 Mo",
            Some(ms_embarque + ms_lettres),
            Ressemblances::par(n, |i, j| 0.5 * (embarque(i, j) + lettres(i, j))),
        ),
    ];
    // Ce que Glucose calcule (fiche 320) : le noyau même, `sens::lettres` et son IDF embarqué.
    let idf = lettres::Idf::embarque().expect("la table de l'IDF se lit");
    let debut = Instant::now();
    let siennes: Vec<lettres::Creux> = textes.iter().map(|t| lettres::lettres(t, idf)).collect();
    let ms_noyau = debut.elapsed().as_secs_f64() * 1000.0;
    // Le temps de la parenté entière (lire, comparer chaque paire, la loi), avant et après.
    let parente_entiere = |avec_lettres: bool| {
        let debut = Instant::now();
        let vecteurs: Vec<Vec<f32>> = textes.iter().filter_map(|t| modele.plonger(t)).collect();
        let s = if avec_lettres {
            let l: Vec<lettres::Creux> = textes.iter().map(|t| lettres::lettres(t, idf)).collect();
            lettres::ressemblances(&vecteurs, &l)
        } else {
            Ressemblances::de(&vecteurs)
        };
        let _ = familles::parente_selon(&vecteurs, s, None);
        debut.elapsed().as_secs_f64()
    };
    println!(
        "parenté entière, {} : {n} textes, {:.2} s avant, {:.2} s avec les lettres",
        p.jeu.nom,
        parente_entiere(false),
        parente_entiere(true)
    );
    out.push(ligne(
        p,
        "**Glucose : embarqué + lettres, IDF fixe (le noyau)**",
        "15 Mo + 0,43 Mo",
        Some(ms_embarque + ms_noyau),
        lettres::ressemblances(&p.sens, &siennes),
    ));
    if let Some((v, ms)) = vecteurs("potion", fichier, p) {
        let potion = |i: usize, j: usize| ressemblance(&v[i], &v[j]);
        out.push(ligne(
            p,
            "potion-multilingual-128M (statique, 256 d)",
            "512 Mo (f32) ; ~130 Mo en octets",
            Some(ms),
            Ressemblances::de(&v),
        ));
        out.push(ligne(
            p,
            "mélange potion + lettres",
            "~130 Mo",
            Some(ms + ms_lettres),
            Ressemblances::par(n, |i, j| 0.5 * (potion(i, j) + lettres(i, j))),
        ));
    }
    if let Some((v, ms)) = vecteurs("e5", fichier, p) {
        out.push(ligne(
            p,
            "multilingual-e5-small (transformeur, plafond)",
            "470 Mo (f32) ; 118 Mo en int8",
            Some(ms),
            Ressemblances::de(&v),
        ));
    }
    out
}
