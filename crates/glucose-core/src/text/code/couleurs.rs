//! **Ce qui se distingue dans un script** (CODE-4) : ses commentaires, ses chaînes, ses nombres, les mots du langage.
//!
//! Quatre tons, pas vingt : quand tout est coloré, rien ne ressort. Un éditeur analyse un programme ; Glucose le donne à lire, et
//! ne se sert ici que de ce qui se reconnaît d'un coup d'œil, sans jamais décider si le programme est juste.
//!
//! Le noyau ne connaît aucune couleur : il dit le ton, le bureau choisit l'encre. Un langage inconnu n'a aucun ton.

use std::ops::Range;

/// Ce qu'un morceau de code est.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ton {
    Commentaire,
    Chaine,
    Nombre,
    Mot,
}

/// Ce qu'il faut savoir d'un langage pour le lire d'un coup d'œil.
struct Grammaire {
    /// Ce qui ouvre un commentaire jusqu'au bout de la ligne.
    ligne: &'static [&'static str],
    /// Ce qui ouvre et ferme un commentaire de plusieurs lignes.
    bloc: Option<(&'static str, &'static str)>,
    /// Ce qui ouvre et ferme une chaîne, les plus longs d'abord ; un seul guillemet ne passe pas la ligne.
    chaines: &'static [&'static str],
    /// Les mots du langage.
    mots: &'static [&'static str],
}

const COMME_C: Option<(&str, &str)> = Some(("/*", "*/"));
const GUILLEMETS: &[&str] = &["\"", "'"];

/// Les mots que presque toute la famille de C partage.
#[rustfmt::skip]
const MOTS_DE_C: &[&str] = &[
    "abstract", "async", "await", "bool", "boolean", "break", "case", "catch", "char", "class", "const", "continue", "default",
    "delete", "do", "double", "else", "enum", "export", "extends", "false", "final", "finally", "float", "for", "from", "func",
    "function", "goto", "if", "implements", "import", "in", "instanceof", "int", "interface", "let", "long", "namespace", "new",
    "null", "nullptr", "of", "override", "package", "private", "protected", "public", "return", "short", "signed", "sizeof",
    "static", "struct", "super", "switch", "template", "this", "throw", "true", "try", "type", "typedef", "typename", "typeof",
    "undefined", "union", "unsigned", "using", "val", "var", "virtual", "void", "volatile", "while", "yield",
];

#[rustfmt::skip] // Des listes de mots : une par ligne, elles prendraient deux écrans.
fn grammaire(langage: &str) -> Option<Grammaire> {
    let g = |ligne, bloc, chaines, mots| Some(Grammaire { ligne, bloc, chaines, mots });
    match langage {
        "python" => g(&["#"], None, &["\"\"\"", "'''", "\"", "'"], &[
            "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
            "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or",
            "pass", "raise", "return", "try", "while", "with", "yield",
        ]),
        "mel" => g(&["//"], COMME_C, &["\""], &[
            "break", "case", "catch", "continue", "default", "do", "else", "false", "float", "for", "global", "if", "in", "int",
            "matrix", "proc", "return", "string", "switch", "true", "vector", "while",
        ]),
        "rust" => g(&["//"], COMME_C, &["\""], &[
            "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if",
            "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct",
            "super", "trait", "true", "type", "unsafe", "use", "where", "while",
        ]),
        "bash" | "fish" => g(&["#"], None, GUILLEMETS, &[
            "case", "do", "done", "elif", "else", "end", "esac", "exit", "export", "fi", "for", "function", "if", "in", "local",
            "return", "set", "then", "until", "while",
        ]),
        "javascript" | "typescript" | "jsx" | "tsx" | "go" => {
            g(&["//"], COMME_C, &["`", "\"", "'"], MOTS_DE_C)
        }
        "c" | "cpp" | "csharp" | "java" | "kotlin" | "swift" | "scala" | "dart" => {
            g(&["//"], COMME_C, GUILLEMETS, MOTS_DE_C)
        }
        "php" => g(&["//", "#"], COMME_C, GUILLEMETS, MOTS_DE_C),
        "json" => g(&[], None, &["\""], &["false", "null", "true"]),
        "toml" | "yaml" => g(&["#"], None, GUILLEMETS, &["false", "null", "true"]),
        "powershell" => g(&["#"], Some(("<#", "#>")), GUILLEMETS, &[]),
        "ruby" | "r" | "julia" | "elixir" | "nim" => g(&["#"], None, GUILLEMETS, &[]),
        "lua" => g(&["--"], Some(("--[[", "]]")), GUILLEMETS, &[
            "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in", "local", "nil", "not", "or",
            "repeat", "return", "then", "true", "until", "while",
        ]),
        "sql" => g(&["--"], COMME_C, GUILLEMETS, &[]),
        "zig" => g(&["//"], None, &["\""], &[]),
        _ => None,
    }
}

/// **Les morceaux de ce code qui ont un ton**, dans l'ordre, disjoints ; le reste n'en a pas. Une seule passe.
pub fn tons(langage: &str, code: &str) -> Vec<(Range<usize>, Ton)> {
    let Some(g) = grammaire(langage) else {
        return Vec::new();
    };
    let mut vus = Vec::new();
    let mut ou = 0;
    while let Some(signe) = code[ou..].chars().next() {
        let reste = &code[ou..];
        let (long, ton) = if let Some(long) = commentaire(&g, reste, code[..ou].chars().next_back())
        {
            (long, Some(Ton::Commentaire))
        } else if let Some(d) = g.chaines.iter().find(|d| reste.starts_with(**d)) {
            (chaine(reste, d), Some(Ton::Chaine))
        } else if signe.is_ascii_digit() {
            (nombre(reste), Some(Ton::Nombre))
        } else if signe.is_alphabetic() || signe == '_' || signe == '$' {
            let suite = |c: char| !(c.is_alphanumeric() || c == '_' || c == '$');
            let long = reste.find(suite).unwrap_or(reste.len());
            (long, g.mots.contains(&&reste[..long]).then_some(Ton::Mot))
        } else {
            (signe.len_utf8(), None)
        };
        if let Some(ton) = ton {
            vus.push((ou..ou + long, ton));
        }
        ou += long;
    }
    vus
}

/// La longueur du nombre qui commence ici : `1.5`, `0xFF`, `1_000`, `2u8` ; un point sans chiffre après n'en est pas (`0..n`).
fn nombre(reste: &str) -> usize {
    let octets = reste.as_bytes();
    let dedans = |i: usize| match octets[i] {
        b'.' => octets.get(i + 1).is_some_and(u8::is_ascii_digit),
        o => o.is_ascii_alphanumeric() || o == b'_',
    };
    (0..octets.len())
        .find(|&i| !dedans(i))
        .unwrap_or(octets.len())
}

/// La longueur du commentaire qui s'ouvre ici. Un `#` collé à un mot n'en ouvre pas (`${#a}`, `a#b`).
fn commentaire(g: &Grammaire, reste: &str, avant: Option<char>) -> Option<usize> {
    if let Some((ouvre, ferme)) = g.bloc.filter(|(o, _)| reste.starts_with(o)) {
        let fin = reste[ouvre.len()..].find(ferme);
        return Some(fin.map_or(reste.len(), |f| ouvre.len() + f + ferme.len()));
    }
    let marque = g.ligne.iter().find(|m| reste.starts_with(**m))?;
    if *marque == "#" && avant.is_some_and(|c| c.is_alphanumeric() || "{$&".contains(c)) {
        return None;
    }
    Some(reste.find('\n').unwrap_or(reste.len()))
}

/// La longueur de la chaîne qui s'ouvre ici par `d` : jusqu'à son pareil, un signe échappé sauté ; un guillemet seul s'arrête
/// au bout de sa ligne, pour qu'une apostrophe oubliée ne teinte pas tout le fichier.
fn chaine(reste: &str, d: &str) -> usize {
    let une_ligne = d.len() == 1 && d != "`";
    let mut ou = d.len();
    while let Some(signe) = reste[ou..].chars().next() {
        if reste[ou..].starts_with(d) {
            return ou + d.len();
        }
        if signe == '\n' && une_ligne {
            return ou;
        }
        ou += signe.len_utf8();
        if signe == '\\' {
            ou += reste[ou..].chars().next().map_or(0, char::len_utf8);
        }
    }
    ou
}

#[cfg(test)]
mod tests;
