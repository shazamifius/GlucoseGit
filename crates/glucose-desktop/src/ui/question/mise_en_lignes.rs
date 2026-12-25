//! Les textes d'une question, coupés en lignes et posés l'une sous l'autre.

use crate::typography::{Face, Typography};

/// Les lignes, l'une sous l'autre depuis `haut`, et le haut de ce qui les suit.
pub(super) fn superposer(lignes: Vec<String>, haut: f32, pas: f32) -> (Vec<(String, f32)>, f32) {
    let n = lignes.len() as f32;
    let posees = lignes
        .into_iter()
        .enumerate()
        .map(|(i, l)| (l, haut + i as f32 * pas))
        .collect();
    (posees, haut + n * pas)
}

/// **Le texte coupé en lignes** qui tiennent dans `largeur` (WRAP-1). Un retour à la ligne
/// du texte en commence une ; une ligne vide sépare deux paragraphes ; les blancs d'une ligne
/// se lisent comme un seul. Un guillemet reste avec ce qu'il ouvre ou ferme, un signe double avec son mot.
pub(super) fn lignes(
    typo: &Typography,
    texte: &str,
    (corps, face): (f32, Face),
    largeur: f32,
) -> Vec<String> {
    let mut sortie = Vec::new();
    for brute in texte.lines() {
        let ligne = d_un_seul_blanc(brute);
        if ligne.is_empty() {
            if sortie.last().is_some_and(|l: &String| !l.is_empty()) {
                sortie.push(String::new());
            }
            continue;
        }
        let avance = |_: usize, c: char| typo.advance(if c == LIE { ' ' } else { c }, corps, face);
        for (debut, fin) in crate::renderer::wrap::wrap_paragraph(&ligne, largeur, avance) {
            sortie.push(ligne[debut..fin].replace(LIE, " "));
        }
    }
    while sortie.last().is_some_and(String::is_empty) {
        sortie.pop();
    }
    sortie
}

/// Le blanc où une ligne ne se coupe pas.
const LIE: char = '\u{a0}';

/// Les mots d'une ligne, un seul blanc entre deux : [`LIE`] là où le français ne coupe pas.
fn d_un_seul_blanc(brute: &str) -> String {
    let mut ligne = String::with_capacity(brute.len());
    for mot in brute.split_whitespace() {
        if !ligne.is_empty() {
            let lie = ligne.ends_with('«') || mot.starts_with(['»', ';', ':', '!', '?']);
            ligne.push(if lie { LIE } else { ' ' });
        }
        ligne.push_str(mot);
    }
    ligne
}
