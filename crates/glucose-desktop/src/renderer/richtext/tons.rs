//! **Les couleurs d'un bloc de code** (CODE-4, fiche 472) : ses fragments se coupent là où un morceau change de ton.
//!
//! Tout bloc dont on connaît le langage, script ou non : ` ```python ` dans une note se lit aussi. Rien ne s'enregistre : le document
//! garde le texte nu, et la couleur se lit de lui à chaque mise en page. Couper un fragment ne déplace aucune lettre : la chasse
//! est fixe, et une avance ne dépend que de sa lettre.

use super::{Fragment, TextLayout};
use glucose_core::text::code::couleurs::{tons, Ton};
use glucose_core::text::{blocks, BlockKind};
use std::ops::Range;

/// Donne leur ton aux morceaux de code de cette mise en page.
pub(super) fn teinter(page: &mut TextLayout, source: &str) {
    if !page.lines.iter().any(|l| l.kind == BlockKind::Code) {
        return;
    }
    let vus = tons_de_la_source(source);
    if vus.is_empty() {
        return;
    }
    let mut coupes = Vec::with_capacity(page.fragments.len() + 2 * vus.len());
    for ligne in &mut page.lines {
        let debut = coupes.len();
        for f in &page.fragments[ligne.fragments.clone()] {
            if ligne.kind == BlockKind::Code {
                couper(f, &vus, &mut coupes);
            } else {
                coupes.push(*f);
            }
        }
        ligne.fragments = debut..coupes.len();
    }
    page.fragments = coupes;
}

/// Les morceaux qui ont un ton, dans l'ordre de la source.
fn tons_de_la_source(source: &str) -> Vec<(Range<usize>, Ton)> {
    let mut vus = Vec::new();
    // Le langage du bloc ouvert, et où son code commence.
    let mut ouvert: Option<(&str, usize)> = None;
    let mut lire = |(langage, debut): (&str, usize), fin: usize| {
        if let Some(code) = source.get(debut..fin) {
            let ici = tons(langage, code).into_iter();
            vus.extend(ici.map(|(r, ton)| (debut + r.start..debut + r.end, ton)));
        }
    };
    for bloc in blocks(source).filter(|b| b.kind == BlockKind::Fence) {
        match ouvert.take() {
            Some(o) => lire(o, bloc.start),
            None => {
                // Le premier mot : les suivants ne sont pas le langage (l'encodage d'un vieux script).
                let mots = source[bloc.range()].trim().trim_start_matches('`');
                let langage = mots.split_whitespace().next().unwrap_or("");
                ouvert = Some((langage, bloc.end + 1));
            }
        }
    }
    // Un bloc qu'on n'a pas fini d'écrire va jusqu'au bout.
    if let Some(o) = ouvert {
        lire(o, source.len());
    }
    vus
}

/// Ce fragment, coupé aux bords des morceaux qui ont un ton.
fn couper(f: &Fragment, vus: &[(Range<usize>, Ton)], sortie: &mut Vec<Fragment>) {
    let premier = vus.partition_point(|(r, _)| r.end <= f.start);
    let mut ou = f.start;
    let mut poser = |debut: usize, fin: usize, ton| {
        if debut < fin {
            sortie.push(Fragment {
                start: debut,
                end: fin,
                ton,
                ..*f
            });
        }
    };
    for (r, ton) in vus[premier..].iter().take_while(|(r, _)| r.start < f.end) {
        let (debut, fin) = (r.start.max(ou), r.end.min(f.end));
        poser(ou, debut, None);
        poser(debut, fin, Some(*ton));
        ou = fin;
    }
    poser(ou, f.end, None);
}

#[cfg(test)]
mod tests;
