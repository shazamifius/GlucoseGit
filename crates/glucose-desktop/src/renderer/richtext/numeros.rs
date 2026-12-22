//! **Les lignes d'un script ont un numéro** (CODE-3, fiche 470) : une erreur de Python ou de Maya dit « line 12 ».
//!
//! Seulement dans une carte qui est un script ([`file_kind::code_range`]) : un bloc de code au milieu d'un texte n'est pas un
//! fichier, sa première ligne n'est la ligne 1 de rien.

use super::TextLayout;
use glucose_core::file_kind;
use glucose_core::text::BlockKind;

/// Donne leur numéro aux lignes du script, repliées ou non : une ligne du fichier, un numéro.
pub(super) fn numeroter(page: &mut TextLayout, source: &str) {
    if file_kind::code_range(source).is_none() {
        return;
    }
    let du_code = page.lines.iter_mut();
    for ligne in du_code.filter(|l| l.kind == BlockKind::Code && l.first) {
        page.numeros += 1;
        ligne.numero = page.numeros;
    }
}
