//! CODE-4 — ce qui a un ton dans un script, et ce qui n'en a pas.

use super::*;
use Ton::{Chaine, Commentaire, Mot, Nombre};

fn lus<'a>(langage: &str, code: &'a str) -> Vec<(&'a str, Ton)> {
    let vus = tons(langage, code);
    vus.into_iter().map(|(r, t)| (&code[r], t)).collect()
}

#[test]
fn code_4_un_script_de_maya() {
    let code = "import maya.cmds as mc  # l'été\ndef f(n=1.5):\n    return \"a # b\" + 'c\\'d'\n";
    assert_eq!(
        lus("python", code),
        [
            ("import", Mot),
            ("as", Mot),
            ("# l'été", Commentaire),
            ("def", Mot),
            ("1.5", Nombre),
            ("return", Mot),
            ("\"a # b\"", Chaine),
            ("'c\\'d'", Chaine),
        ]
    );
    assert_eq!(
        lus("mel", "global proc a() { // b\n int $if = 2; /* c\n d */ }"),
        [
            ("global", Mot),
            ("proc", Mot),
            ("// b", Commentaire),
            ("int", Mot),
            ("2", Nombre),
            ("/* c\n d */", Commentaire),
        ]
    );
}

/// Une docstring passe les lignes ; une apostrophe oubliée ne teinte que la sienne ; rien de fermé n'est requis.
#[test]
fn code_4_une_chaine_s_arrete_ou_il_faut() {
    assert_eq!(
        lus("python", "'''a\n'b' '''1"),
        [("'''a\n'b' '''", Chaine), ("1", Nombre)]
    );
    assert_eq!(lus("python", "'a\n2"), [("'a", Chaine), ("2", Nombre)]);
    assert_eq!(lus("python", "\"\"\"a\\"), [("\"\"\"a\\", Chaine)]);
    assert_eq!(lus("javascript", "`a\nb`"), [("`a\nb`", Chaine)]);
    assert_eq!(lus("c", "/* a"), [("/* a", Commentaire)]);
}

#[test]
fn code_4_un_mot_est_entier_et_un_diese_colle_n_est_rien() {
    assert_eq!(lus("python", "format _if x1 ifs"), []);
    assert_eq!(lus("bash", "a#b ${#c} # d"), [("# d", Commentaire)]);
    assert_eq!(lus("text", "if 1 'a'"), [], "un texte n'est pas un langage");
    let nombres = lus("rust", "0..n 1.5 0xFF_u8 2.");
    assert_eq!(
        nombres.iter().map(|n| n.0).collect::<Vec<_>>(),
        ["0", "1.5", "0xFF_u8", "2"]
    );
}

/// Sur n'importe quoi, les morceaux sont dans l'ordre, disjoints, et tombent sur des signes entiers.
#[test]
fn code_4_n_importe_quoi_se_lit() {
    let signes = [
        "'", "\"", "\\", "\n", "#", "/*", "*/", "é", "1", "if", "`", " ", "😀", "\"\"\"",
    ];
    let mut graine = 7u64;
    for _ in 0..3_000 {
        let code: String = (0..12)
            .map(|_| {
                graine = graine
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1);
                signes[(graine >> 33) as usize % signes.len()]
            })
            .collect();
        for langage in ["python", "c", "javascript", "lua"] {
            let mut fin = 0;
            for (r, _) in tons(langage, &code) {
                assert!(fin <= r.start && r.start < r.end, "{code:?}");
                assert!(code.get(r.clone()).is_some(), "{code:?}");
                fin = r.end;
            }
        }
    }
}
