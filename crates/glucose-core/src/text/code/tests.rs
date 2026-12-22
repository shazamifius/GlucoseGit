use super::*;
use crate::file_kind::as_markdown;

/// La carte de ce script, et ce que `|` y choisit : un curseur, ou une ancre puis une tête.
fn carte(code: &str) -> (String, Selection) {
    let texte = as_markdown("a.py", &code.replace('|', ""), false);
    let debut = file_kind::code_range(&texte).expect("un script").start;
    let barres: Vec<usize> = code.match_indices('|').map(|(i, _)| i).collect();
    let ancre = debut + barres[0];
    let tete = barres.get(1).map_or(ancre, |b| debut + b - 1);
    let sel = Selection {
        anchor: ancre,
        head: tete,
    };
    (texte, sel)
}

fn montrer(texte: &str, sel: Selection) -> String {
    let code = file_kind::code_range(texte).expect("toujours un script");
    let mut t = texte.to_string();
    t.insert(sel.end(), '|');
    if !sel.is_empty() {
        t.insert(sel.start(), '|');
    }
    t[code.start..code.end + if sel.is_empty() { 1 } else { 2 }].to_string()
}

fn joue(code: &str, arriere: bool) -> String {
    let (mut texte, sel) = carte(code);
    let sel = indenter(&mut texte, sel, arriere).expect("dans le code");
    montrer(&texte, sel)
}

#[test]
fn code_2_tab_ecrit_le_cran_du_script() {
    assert_eq!(joue("|x", false), "    |x");
    assert_eq!(joue("if a:\n  b\n|c", false), "if a:\n  b\n  |c");
    assert_eq!(joue("if a:\n\tb\n|c", false), "if a:\n\tb\n\t|c");
    assert_eq!(joue("a |= 1", false), "a     |= 1");
}

#[test]
fn code_2_tab_et_maj_tab_prennent_chaque_ligne_choisie() {
    assert_eq!(joue("a|a\n\nb|b\nc", false), "    a|a\n\n    b|b\nc");
    assert_eq!(joue("|aa\nbb\n|cc", false), "|    aa\n    bb\n|cc");
    assert_eq!(joue("    a|a\n\n    b|b\nc", true), "a|a\n\nb|b\nc");
    assert_eq!(joue("\ta|a\n\tb|b", true), "a|a\nb|b");
}

#[test]
fn code_2_maj_tab_ne_retire_que_des_blancs() {
    assert_eq!(joue("    x = |1", true), "x = |1");
    assert_eq!(joue("  |x\n    y", true), "|x\n    y");
    assert_eq!(joue("|x", true), "|x");
    assert_eq!(joue("  |  x", true), "|x");
}

#[test]
fn code_2_entree_garde_le_retrait_et_la_fin_de_ligne() {
    let ligne = |code: &str| {
        let (texte, sel) = carte(code);
        a_la_ligne(&texte, sel).expect("dans le code")
    };
    assert_eq!(ligne("if a:\n    b|"), "\n    ");
    assert_eq!(ligne("\tb|c"), "\n\t");
    assert_eq!(ligne("  |  b"), "\n  ");
    assert_eq!(ligne("|b"), "\n");
    assert_eq!(ligne("a:\r\n  b|\r\n"), "\r\n  ");
}

/// **Un texte ordinaire ne change pas**, ni le titre d'un script, ni une sélection qui en déborde.
#[test]
fn code_2_hors_du_code_rien_ne_change() {
    let script = as_markdown("a.py", "x", false);
    let tout = Selection::all(&script);
    for (texte, sel) in [
        ("un texte", Selection::at(3)),
        ("- une puce", Selection::at(5)),
        (script.as_str(), Selection::at(5)),
        (script.as_str(), tout),
    ] {
        let mut t = texte.to_string();
        assert_eq!(a_la_ligne(texte, sel), None);
        assert_eq!(indenter(&mut t, sel, false), None);
        assert_eq!(indenter(&mut t, sel, true), None);
        assert_eq!(t, texte);
    }
}
