//! **Une mise en page part de celle d'avant** (REPRISE-1, 🐞 431, fiche 627) : une lettre ne refait que son paragraphe.
//!
//! En saisie, un paragraphe se met en page seul : ses mots, son genre et la largeur suffisent. Les tableaux et les formules, qui
//! regardent leurs voisins, n'existent qu'au repos (TABLE-3). Les blocs du haut et du bas qui n'ont pas changé se reprennent donc
//! tels quels ; ceux du bas glissent de ce que la frappe a ajouté.

use super::{habiller, poser_les_blocs, TextBox, TextLayout, TextMode};
use crate::renderer::math::MathRenderer;
use crate::typography::Typography;
use glucose_core::text::{blocks, Block, BlockKind};
use std::rc::Rc;

#[cfg(test)]
thread_local! {
    /// Combien de paragraphes se sont vraiment mis en page, sur ce fil.
    pub(crate) static PARAGRAPHES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// La mise en page de `source`, sans puis avec ses numéros et ses tons (la même s'il n'y a pas de code). `avant` : un texte et sa
/// mise en page nue, à la même largeur et dans le même mode ; n'importe lequel est juste, le plus proche est le plus rapide.
pub(crate) fn reprendre(
    polices: (&Typography, &MathRenderer),
    avant: Option<(&str, &TextLayout)>,
    source: &str,
    bx: TextBox,
    mode: TextMode,
) -> (Rc<TextLayout>, Rc<TextLayout>) {
    let liste: Vec<Block> = blocks(source).collect();
    let mut nue = TextLayout::default();
    match avant.filter(|_| mode == TextMode::Source) {
        Some(avant) => partir_de(&mut nue, polices, avant, (source, &liste), bx),
        None => poser_les_blocs(&mut nue, polices, source, &liste, bx, mode),
    }
    let nue = Rc::new(nue);
    if !nue.lines.iter().any(|l| l.kind == BlockKind::Code) {
        return (Rc::clone(&nue), nue);
    }
    let mut habillee = TextLayout::clone(&nue);
    habiller(&mut habillee, source);
    (nue, Rc::new(habillee))
}

fn partir_de(
    out: &mut TextLayout,
    polices: (&Typography, &MathRenderer),
    (texte, page): (&str, &TextLayout),
    (source, liste): (&str, &[Block]),
    bx: TextBox,
) {
    let anciens: Vec<Block> = blocks(texte).collect();
    let pareils = |(a, b): &(&Block, &Block)| {
        (a.kind, a.prefix, a.suffix) == (b.kind, b.prefix, b.suffix)
            && a.slice(texte) == b.slice(source)
    };
    let haut = anciens.iter().zip(liste).take_while(pareils).count();
    let reste = anciens.len().min(liste.len()) - haut;
    let du_bas = anciens.iter().rev().zip(liste.iter().rev());
    let bas = du_bas.take(reste).take_while(pareils).count();

    // Où commence un bloc dans la page d'avant : sa première ligne, son premier morceau.
    let place = |rang: usize| match anciens.get(rang) {
        Some(b) => (
            page.lines.partition_point(|l| l.paragraph_start < b.start),
            page.fragments.partition_point(|f| f.start < b.start),
        ),
        None => (page.lines.len(), page.fragments.len()),
    };
    let (lignes, morceaux) = place(haut);
    out.lines.extend_from_slice(&page.lines[..lignes]);
    out.fragments.extend_from_slice(&page.fragments[..morceaux]);
    poser_les_blocs(
        out,
        polices,
        source,
        &liste[haut..liste.len() - bas],
        bx,
        TextMode::Source,
    );
    if bas == 0 {
        return;
    }
    let (lignes, morceaux) = place(anciens.len() - bas);
    let (vieux, neuf) = (
        anciens[anciens.len() - bas].start,
        liste[liste.len() - bas].start,
    );
    let (vieux_rang, rang) = (morceaux, out.fragments.len());
    out.lines
        .extend(page.lines[lignes..].iter().cloned().map(|mut l| {
            for place in [&mut l.start, &mut l.end, &mut l.paragraph_start] {
                *place = *place - vieux + neuf;
            }
            // Un filet ne porte aucun morceau, et sa plage vide ne désigne rien.
            if !matches!(l.kind, BlockKind::Rule | BlockKind::TableRule) {
                l.fragments =
                    l.fragments.start - vieux_rang + rang..l.fragments.end - vieux_rang + rang;
            }
            l
        }));
    out.fragments
        .extend(page.fragments[morceaux..].iter().map(|f| super::Fragment {
            start: f.start - vieux + neuf,
            end: f.end - vieux + neuf,
            ..*f
        }));
}

#[cfg(test)]
#[path = "reprise_tests.rs"]
mod tests;
