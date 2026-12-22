//! **Écrire un script comme du code** (CODE-2, fiche 469) : `Tab` indente, `Maj+Tab` désindente, `Entrée` garde le retrait.
//!
//! Rien de tout cela n'a de sens dans un texte ordinaire : chaque geste rend `None` quand le curseur n'est pas dans le code
//! d'une carte de script ([`file_kind::code_range`]), et la touche garde alors son sens d'avant.
//!
//! **Le script décide de ses signes** : sa propre unité de retrait, ses propres fins de ligne. Un fichier tabulé reste
//! tabulé, un fichier de Windows reste de Windows.

pub mod couleurs;

use super::selection::{line_start, replace, Selection};
use crate::file_kind;
use std::ops::Range;

/// Le code où tombe cette sélection, entière.
fn code_de(texte: &str, sel: Selection) -> Option<Range<usize>> {
    let code = file_kind::code_range(texte)?;
    (code.start <= sel.start() && sel.end() <= code.end).then_some(code)
}

/// Les blancs qui ouvrent cette ligne.
fn retrait(ligne: &str) -> &str {
    &ligne[..ligne.len() - ligne.trim_start_matches([' ', '\t']).len()]
}

/// **Un cran de retrait, tel que ce script l'écrit** : une tabulation s'il en ouvre une ligne ; sinon son plus petit
/// retrait d'au moins deux espaces ; sinon quatre espaces, ce que demande Python (PEP 8).
fn cran(code: &str) -> String {
    let mut petit = None;
    for ligne in code.lines().filter(|l| !l.trim().is_empty()) {
        let blancs = retrait(ligne);
        if blancs.starts_with('\t') {
            return "\t".into();
        }
        if blancs.len() > 1 {
            petit = Some(petit.map_or(blancs.len(), |p: usize| p.min(blancs.len())));
        }
    }
    " ".repeat(petit.unwrap_or(4))
}

/// **`Entrée`** : ce qu'elle écrit — la fin de ligne du script, puis le retrait de la ligne où l'on est, au plus jusqu'au
/// curseur.
pub fn a_la_ligne(texte: &str, sel: Selection) -> Option<String> {
    let code = code_de(texte, sel)?;
    let debut = line_start(texte, sel.start()).max(code.start);
    let fin = if texte[code].contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    Some(format!("{fin}{}", retrait(&texte[debut..sel.start()])))
}

/// **`Tab`** : un cran, là où est le curseur ; ou devant chaque ligne choisie. **`Maj+Tab`** (`arriere`) en retire un à
/// chaque ligne touchée. Rend la sélection d'après, qui tient les mêmes lettres.
pub fn indenter(texte: &mut String, sel: Selection, arriere: bool) -> Option<Selection> {
    let code = code_de(texte, sel)?;
    let cran = cran(&texte[code.clone()]);
    let choisi = &texte[sel.start()..sel.end()];
    if !arriere && !choisi.contains('\n') {
        return Some(replace(texte, sel, &cran));
    }
    let debut = line_start(texte, sel.start()).max(code.start);
    // Une sélection qui finit au début d'une ligne ne prend pas cette ligne : rien n'y est choisi.
    let fin = sel.end() - usize::from(choisi.ends_with('\n'));
    let mut neuf = String::with_capacity(texte.len());
    let (mut ancre, mut tete) = (sel.anchor, sel.head);
    neuf.push_str(&texte[..debut]);
    let mut ou = debut;
    for ligne in texte[debut..].split_inclusive('\n') {
        if ou > fin {
            neuf.push_str(&texte[ou..]);
            break;
        }
        let retires = if arriere { a_retirer(ligne, &cran) } else { 0 };
        let vide = ligne.trim().is_empty();
        let ajoute = if arriere || vide { "" } else { &cran };
        for (bout, avant) in [(&mut ancre, sel.anchor), (&mut tete, sel.head)] {
            if avant > ou {
                *bout = *bout + ajoute.len() - retires.min(avant - ou);
            }
        }
        neuf.push_str(ajoute);
        neuf.push_str(&ligne[retires..]);
        ou += ligne.len();
    }
    *texte = neuf;
    Some(Selection {
        anchor: ancre,
        head: tete,
    })
}

/// Combien de blancs un cran de moins retire à cette ligne : une tabulation, ou des espaces jusqu'à un cran.
fn a_retirer(ligne: &str, cran: &str) -> usize {
    if ligne.starts_with('\t') {
        return 1;
    }
    let espaces = ligne.len() - ligne.trim_start_matches(' ').len();
    espaces.min(if cran == "\t" { 4 } else { cran.len() })
}

#[cfg(test)]
mod tests;
