//! **La première différence à l'œil** entre deux documents (extrait de `singe_tests.rs`, qui tenait à 600 lignes).

/// **La première différence à l'œil** entre deux documents, ou rien : leurs textes de débogage
/// comparés morceau par morceau, chaque nombre à un pixel près au zoom maximal
/// ([`Viewport::MAX_SCALE`], où une unité du document vaut un pixel d'écran).
///
/// Une translation se défait en appliquant son opposé (`Edit::Translation`) : en virgule
/// flottante, `(x + d) - d` peut différer de `x` d'un dernier chiffre (le singe l'a vu, fiche
/// 230 § 3). `fixed.rs` a mesuré cette dérive — invisible — et gardé les `f64` : exiger
/// l'égalité au bit près jugerait ce que personne ne voit.
pub(super) fn difference(
    attendu: &impl std::fmt::Debug,
    vu: &impl std::fmt::Debug,
) -> Option<String> {
    let (a, v) = (format!("{attendu:?}"), format!("{vu:?}"));
    let (ma, mv) = (morceaux(&a), morceaux(&v));
    let pres = 1.0 / glucose_core::types::Viewport::MAX_SCALE;
    for (i, (x, y)) in ma.iter().zip(&mv).enumerate() {
        let pareil = match (x, y) {
            (Morceau::Nombre(p), Morceau::Nombre(q)) => (p - q).abs() <= pres,
            _ => x == y,
        };
        if !pareil {
            let avant: String = ma[i.saturating_sub(6)..i]
                .iter()
                .map(Morceau::dire)
                .collect();
            return Some(format!("…{avant} : attendu {}, vu {}", x.dire(), y.dire()));
        }
    }
    (ma.len() != mv.len()).then(|| format!("{} morceaux attendus, {} vus", ma.len(), mv.len()))
}

/// Un morceau du texte d'un document : un nombre hors des chaînes, ou ce qui l'entoure.
#[derive(Debug, PartialEq)]
enum Morceau<'a> {
    Nombre(f64),
    Texte(&'a str),
}

impl Morceau<'_> {
    fn dire(&self) -> String {
        match self {
            Morceau::Nombre(n) => n.to_string(),
            Morceau::Texte(t) => t.to_string(),
        }
    }
}

/// Coupe le texte de débogage en morceaux : un nombre commence par un chiffre (ou un signe
/// moins suivi d'un chiffre) qui ne prolonge pas un mot, hors des guillemets.
fn morceaux(s: &str) -> Vec<Morceau<'_>> {
    let b = s.as_bytes();
    let (mut out, mut debut, mut i, mut chaine) = (Vec::new(), 0, 0, false);
    while i < b.len() {
        let c = b[i];
        if chaine {
            i += if c == b'\\' { 2 } else { 1 };
            chaine &= c != b'"';
            continue;
        }
        let colle = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_');
        let chiffre = |k: usize| b.get(k).is_some_and(u8::is_ascii_digit);
        if !colle && (chiffre(i) || (c == b'-' && chiffre(i + 1))) {
            let mut j = i + 1;
            while j < b.len() && (b[j].is_ascii_digit() || b".eE+-".contains(&b[j])) {
                j += 1;
            }
            if let Ok(n) = s[i..j].parse::<f64>() {
                out.push(Morceau::Texte(&s[debut..i]));
                out.push(Morceau::Nombre(n));
                (debut, i) = (j, j);
                continue;
            }
        }
        chaine = c == b'"';
        i += 1;
    }
    out.push(Morceau::Texte(&s[debut..]));
    out
}
