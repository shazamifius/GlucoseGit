//! **Ce qu'une page dit d'elle-même** pour qu'on la montre (fiche 202) : son titre et sa
//! description, lus dans ses balises d'aperçu — Open Graph (`og:title`, `og:description`,
//! ogp.me), puis celles de Twitter, puis `<title>` et la description des moteurs.
//!
//! C'est ce que Milanote et Miro lisent quand on y colle une adresse ; une page qui n'en
//! déclare aucune garde au moins son adresse. Pur, comme le reste de [`super`] : aucune ligne
//! de réseau, éprouvé partout.

/// L'aperçu d'une page : son adresse, et ce qu'elle déclare d'elle-même.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Apercu {
    pub adresse: String,
    pub titre: Option<String>,
    pub description: Option<String>,
    /// Les adresses de toutes ses photos, la sienne d'abord (fiche 523).
    pub photos: Vec<String>,
}

/// Au-delà, une description se coupe : sous un nœud, elle annonce la page, elle ne la
/// remplace pas. Celle que Google montre sous un résultat tient en environ 160 signes ; on en
/// laisse deux fois plus, la place d'un paragraphe court.
const DESCRIPTION_MAX: usize = 320;

/// **L'aperçu de cette page**, lu dans son HTML.
pub fn apercu_de_la_page(adresse: &str, html: &str) -> Apercu {
    let titre = meta(html, &["og:title", "twitter:title"]).or_else(|| titre_du_document(html));
    let description = meta(
        html,
        &["og:description", "twitter:description", "description"],
    )
    .map(|d| couper(&d, DESCRIPTION_MAX));
    Apercu {
        adresse: adresse.trim().to_string(),
        titre,
        description,
        photos: super::photos::photos_de_la_page(html, adresse.trim()),
    }
}

/// Le contenu de la première balise `<meta>` qui porte l'un de ces noms, dans l'ordre des noms
/// — `property` (Open Graph) ou `name` (Twitter, les moteurs). Le nom se compare **entier** :
/// `og:title:alt` n'est pas `og:title`.
fn meta(html: &str, noms: &[&str]) -> Option<String> {
    let bas = html.to_ascii_lowercase();
    let balises: Vec<(usize, usize)> = bas
        .match_indices("<meta")
        .map(|(i, _)| (i, bas[i..].find('>').map_or(bas.len(), |f| i + f)))
        .collect();
    noms.iter().find_map(|nom| {
        balises.iter().find_map(|&(debut, fin)| {
            let balise = &bas[debut..fin];
            let porte = ["property", "name"]
                .iter()
                .any(|a| super::attribut(balise, a).as_deref() == Some(nom));
            porte
                .then(|| super::attribut(&html[debut..fin], "content"))
                .flatten()
                .map(|c| propre(&c))
                .filter(|c| !c.is_empty())
        })
    })
}

/// Le `<title>` du document, à défaut de balise d'aperçu.
fn titre_du_document(html: &str) -> Option<String> {
    let bas = html.to_ascii_lowercase();
    let ouvre = bas.find("<title")?;
    let debut = ouvre + bas[ouvre..].find('>')? + 1;
    let fin = debut + bas[debut..].find("</title")?;
    Some(propre(&html[debut..fin])).filter(|t| !t.is_empty())
}

/// Les entités HTML rendues à leurs signes, les blancs réduits à un seul.
pub(super) fn propre(brut: &str) -> String {
    let mut s = String::with_capacity(brut.len());
    let mut reste = brut;
    while let Some(i) = reste.find('&') {
        s.push_str(&reste[..i]);
        reste = &reste[i..];
        match reste.find(';').filter(|&f| f <= 10).and_then(|f| {
            let signe = entite(&reste[1..f])?;
            Some((signe, f))
        }) {
            Some((signe, f)) => {
                s.push(signe);
                reste = &reste[f + 1..];
            }
            None => {
                s.push('&');
                reste = &reste[1..];
            }
        }
    }
    s.push_str(reste);
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Le signe d'une entité : nommée parmi les courantes, ou numérique (`#39`, `#x27`).
fn entite(nom: &str) -> Option<char> {
    let numero = match nom.strip_prefix('#') {
        Some(n) => match n.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16).ok()?,
            None => n.parse().ok()?,
        },
        None => {
            return Some(match nom {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                _ => return None,
            })
        }
    };
    char::from_u32(numero)
}

/// Coupe au dernier mot entier avant `max` signes, et le dit d'un « … ».
fn couper(texte: &str, max: usize) -> String {
    if texte.chars().count() <= max {
        return texte.to_string();
    }
    let tete: String = texte.chars().take(max).collect();
    let tete = tete.rsplit_once(' ').map_or(tete.as_str(), |(t, _)| t);
    format!("{}…", tete.trim_end_matches([',', ';', ':', '.', ' ']))
}

#[cfg(test)]
#[path = "apercu_tests.rs"]
mod tests;
