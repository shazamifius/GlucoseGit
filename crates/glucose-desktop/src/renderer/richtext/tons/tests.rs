//! CODE-4 — les couleurs d'un bloc de code : les bonnes lettres, et pas une de déplacée.

use super::*;
use crate::renderer::card::card_text_layout;
use crate::renderer::richtext::TextMode;
use crate::renderer::Renderer;

fn page(source: &str, mode: TextMode) -> TextLayout {
    let r = Renderer::new();
    card_text_layout(r.kit().typography, r.kit().math, source, 240.0, mode)
}

/// Les morceaux teintés, dans l'ordre où ils se peignent.
fn teintes(source: &str, mode: TextMode) -> Vec<(&str, Ton)> {
    let p = page(source, mode);
    let tous = p.fragments.iter();
    tous.filter_map(|f| Some((&source[f.start..f.end], f.ton?)))
        .collect()
}

const NOTE: &str = "if 1 # un titre\n\n```python\nif a: # oui\n    '''b\n    c''' + 2\n```\n\nif 3\n\n```\nif 4\n```";

#[test]
fn code_4_un_bloc_dont_on_connait_le_langage_se_colore() {
    use Ton::{Chaine, Commentaire, Mot, Nombre};
    for mode in [TextMode::Rendered, TextMode::Source] {
        assert_eq!(
            teintes(NOTE, mode),
            [
                ("if", Mot),
                ("# oui", Commentaire),
                ("'''b", Chaine),
                ("    c'''", Chaine),
                ("2", Nombre),
            ]
        );
    }
    // L'encodage retenu après le langage (fiche 471) n'en est pas un morceau.
    assert_eq!(
        teintes("```mel windows-1252\nproc\n```", TextMode::Rendered),
        [("proc", Mot)]
    );
    // Un bloc pas encore fermé se colore déjà.
    assert_eq!(teintes("```python\nif", TextMode::Source), [("if", Mot)]);
}

/// Mêmes lignes, mêmes largeurs, mêmes octets couverts qu'un bloc sans langage : seule la couleur change.
#[test]
fn code_4_la_couleur_ne_deplace_rien() {
    let nu = NOTE.replace("python", "pythan");
    for mode in [TextMode::Rendered, TextMode::Source] {
        let (a, b) = (page(NOTE, mode), page(&nu, mode));
        assert!(a.fragments.len() > b.fragments.len());
        assert_eq!(a.lines.len(), b.lines.len());
        for (la, lb) in a.lines.iter().zip(&b.lines) {
            assert_eq!((la.start, la.end), (lb.start, lb.end));
            // Hors du code, le nom du langage : « pythan » n'a pas la largeur de « python ».
            if la.kind == BlockKind::Code {
                assert_eq!(la.largeur, lb.largeur);
            }
            let couvert = |p: &TextLayout, l| -> Vec<usize> {
                p.fragments_of(l)
                    .iter()
                    .flat_map(|f| f.start..f.end)
                    .collect()
            };
            assert_eq!(couvert(&a, la), couvert(&b, lb));
        }
    }
}

/// Un mot coupé par la fin d'une ligne garde son ton des deux côtés.
#[test]
fn code_4_un_morceau_replie_garde_son_ton() {
    let source = format!("```python\n'{}'\n```", "abc ".repeat(40));
    let p = page(&source, TextMode::Rendered);
    assert!(p.lines.len() > 2);
    assert!(p.fragments.iter().all(|f| f.ton == Some(Ton::Chaine)));
}
