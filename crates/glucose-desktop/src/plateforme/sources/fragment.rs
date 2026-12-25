//! **Ce que le HTML d'une image glissée en dit** (fiche 462) : ses adresses, de la plus grande à celle que la page
//! montrait.
//!
//! Un navigateur qui glisse une image livre la balise telle que la page l'a écrite. Elle porte ce qu'aucun autre
//! format ne dit : l'adresse de l'image elle-même — le lien, lui, mène souvent à une page —, et `srcset`, la liste des
//! tailles que le site garde.

use super::attribut;

/// **Les adresses de la seule image de ce fragment**, la plus grande d'abord ; vide si ce n'est pas une image glissée.
/// Un texte choisi dans un article porte aussi ses images : ce n'est pas elles qu'on dépose.
pub fn image_du_fragment(html: &str) -> Vec<String> {
    let mut images = Vec::new();
    let mut reste = html;
    while let Some(debut) = reste.find('<') {
        if !reste[..debut].trim().is_empty() {
            return Vec::new();
        }
        let fin = fin_de_balise(&reste[debut..]).map_or(reste.len(), |f| debut + f);
        let balise = &reste[debut..fin];
        if balise
            .get(..4)
            .is_some_and(|b| b.eq_ignore_ascii_case("<img"))
        {
            images.push(balise);
        }
        reste = &reste[fin..];
    }
    match images.as_slice() {
        [une] if reste.trim_matches(['\0', ' ', '\n', '\r', '\t']).is_empty() => adresses_de(une),
        _ => Vec::new(),
    }
}

/// **Le fragment que Windows garde sous « HTML Format »** (`CF_HTML`) : un en-tête qui dit où il commence et où il
/// finit, en octets depuis le début, puis la page en UTF-8. Vide si l'en-tête ment.
/// <https://learn.microsoft.com/en-us/windows/win32/dataxchg/html-clipboard-format>
#[cfg_attr(not(windows), allow(dead_code))]
pub fn fragment_de_windows(octets: &[u8]) -> String {
    let page = octets.iter().position(|o| *o == b'<').unwrap_or(0);
    let en_tete = String::from_utf8_lossy(&octets[..page]);
    let rang = |nom: &str| -> Option<usize> {
        let ligne = en_tete
            .split(['\r', '\n'])
            .find_map(|l| l.strip_prefix(nom))?;
        ligne.trim().parse().ok()
    };
    let fragment = rang("StartFragment:")
        .zip(rang("EndFragment:"))
        .and_then(|(debut, fin)| octets.get(debut..fin));
    String::from_utf8_lossy(fragment.unwrap_or_default()).into_owned()
}

/// Où finit la balise qui ouvre ce texte, son `>` compris : un `>` entre guillemets est celui d'un titre.
fn fin_de_balise(texte: &str) -> Option<usize> {
    let mut guillemet = None;
    for (i, c) in texte.char_indices() {
        match (guillemet, c) {
            (Some(g), _) if g == c => guillemet = None,
            (None, '"' | '\'') => guillemet = Some(c),
            (None, '>') => return Some(i + 1),
            _ => {}
        }
    }
    None
}

/// Les tailles de `srcset`, la plus grande d'abord, puis `src`.
fn adresses_de(balise: &str) -> Vec<String> {
    let mut tailles = attribut(balise, "srcset").map_or_else(Vec::new, |s| tailles(&s));
    tailles.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut adresses, mut vues) = (Vec::new(), std::collections::HashSet::new());
    for a in tailles
        .into_iter()
        .map(|(_, a)| a)
        .chain(attribut(balise, "src"))
    {
        let a = if a.starts_with("//") {
            format!("https:{a}")
        } else {
            a
        };
        if super::decouper(&a).is_some() && vues.insert(a.clone()) {
            adresses.push(a);
        }
    }
    adresses
}

/// **Une liste `srcset`** (HTML, § 4.8.4.2.1) : une adresse, puis sa largeur (`640w`) ou sa densité (`2x`), une si elle
/// n'en dit pas. Une adresse peut porter une virgule : seul un blanc la finit.
fn tailles(srcset: &str) -> Vec<(f64, String)> {
    let mut v = Vec::new();
    let mut reste = srcset;
    loop {
        reste = reste.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        if reste.is_empty() {
            return v;
        }
        let fin = reste.find(char::is_whitespace).unwrap_or(reste.len());
        let adresse = reste[..fin].trim_end_matches(',');
        let seule = adresse.len() < fin;
        reste = &reste[fin..];
        let mut taille = 1.0;
        if !seule {
            let virgule = reste.find(',').unwrap_or(reste.len());
            let dite = reste[..virgule].trim();
            taille = dite
                .get(..dite.len().saturating_sub(1))
                .and_then(|n| n.parse().ok())
                .unwrap_or(1.0);
            reste = &reste[virgule..];
        }
        v.push((taille, adresse.to_string()));
    }
}

#[cfg(test)]
#[path = "fragment_tests.rs"]
mod tests;
