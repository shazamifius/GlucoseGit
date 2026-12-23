//! **Toutes les photos qu'une page montre** (fiche 523) : celle qu'elle déclare d'abord, puis ses balises `<img>`,
//! dans son ordre. Pur : aucune ligne de réseau.
//!
//! Une page porte aussi des icônes, des avatars, des mesureurs d'un pixel. Ce que son HTML dit déjà trop petit s'écarte
//! ici ; le reste se juge aux pixels reçus ([`assez_grande`]).

use super::{attribut, declarees, decouper, famille, suite, Adresse};
use std::collections::HashSet;

/// En dessous, sur un côté, une image est un pictogramme et non une photo. Nombre de ressenti (essayé : 120).
const COTE_MIN: u32 = 120;

/// Au-delà, on s'arrête : la page d'un inconnu ne décide pas de la mémoire qu'elle prend.
const PHOTOS_MAX: usize = 100;

/// Cette taille est-elle celle d'une photo ?
pub fn assez_grande((w, h): (u32, u32)) -> bool {
    w.min(h) >= COTE_MIN
}

/// **Les adresses des photos de cette page**, chacune une fois, à sa plus grande taille annoncée.
pub fn photos_de_la_page(html: &str, adresse: &str) -> Vec<String> {
    let Some(page) = decouper(adresse) else {
        return Vec::new();
    };
    let bas = html.to_ascii_lowercase();
    let balises = bas.match_indices("<img").filter_map(|(i, _)| {
        let fin = bas[i..].find('>')? + i;
        photo_d_une_balise(&html[i..fin], &page)
    });
    // La même image recadrée pour un autre réseau n'est pas une photo de plus.
    let mut siennes = declarees(html, "og:image");
    if siennes.is_empty() {
        siennes = declarees(html, "twitter:image");
    }
    let mut vues = HashSet::new();
    (siennes.into_iter())
        .chain(balises)
        .filter(|url| vues.insert(famille(url)))
        .take(PHOTOS_MAX)
        .collect()
}

/// La plus grande image d'une balise ; rien si elle se dit petite, dessinée, ou écrite dans la page même.
fn photo_d_une_balise(balise: &str, page: &Adresse) -> Option<String> {
    let petite = |nom| {
        let cote = attribut(balise, nom).and_then(|v| v.trim().parse::<u32>().ok());
        cote.is_some_and(|c| c < COTE_MIN)
    };
    if petite("width") || petite("height") {
        return None;
    }
    let jeu = |nom| attribut(balise, nom).and_then(|v| la_plus_grande(&v));
    let url = jeu("srcset")
        .or_else(|| jeu("data-srcset"))
        .or_else(|| attribut(balise, "data-src"))
        .or_else(|| attribut(balise, "src"))?;
    let chemin = url.split(['?', '#']).next().unwrap_or_default();
    if url.trim().is_empty() || url.starts_with("data:") || chemin.ends_with(".svg") {
        return None;
    }
    suite(page, &url).map(|a| en_texte(&a))
}

/// D'un `srcset`, l'adresse au plus grand descripteur (`640w`, `2x`). Les candidats se séparent d'une virgule **et d'un
/// blanc** : une adresse peut porter une virgule.
fn la_plus_grande(jeu: &str) -> Option<String> {
    let mut meilleure: Option<(f64, &str)> = None;
    let mut mots = jeu.split_whitespace().peekable();
    while let Some(url) = mots.next() {
        let seule = url.ends_with(',');
        let taille = mots
            .next_if(|m| !seule && m.trim_end_matches(',').ends_with(['w', 'x']))
            .and_then(|m| m.trim_end_matches([',', 'w', 'x']).parse().ok())
            .unwrap_or(1.0);
        if meilleure.is_none_or(|(t, _)| taille > t) {
            meilleure = Some((taille, url.trim_end_matches(',')));
        }
    }
    meilleure.map(|(_, url)| url.to_string())
}

fn en_texte(a: &Adresse) -> String {
    let (schema, port) = if a.securise {
        ("https", 443)
    } else {
        ("http", 80)
    };
    match a.port == port {
        true => format!("{schema}://{}{}", a.hote, a.chemin),
        false => format!("{schema}://{}:{}{}", a.hote, a.port, a.chemin),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "https://exemple.fr/voyage/jour1.html";

    #[test]
    fn choix_523_les_photos_d_une_page_dans_son_ordre_chacune_une_fois() {
        let html = r#"<meta property="og:image" content="https://exemple.fr/une.jpg">
            <meta name="twitter:image" content="https://exemple.fr/une-carree.jpg">
            <img src="/une.jpg"><IMG src="deux.jpg?l=2&amp;h=3">
            <img src="petite.jpg" srcset="p.jpg 320w, g,1.jpg 1280w, m.jpg 640w">
            <img data-src="//cdn.exemple.fr:8443/quatre.webp" src="data:image/gif;base64,R0">
            <img src="deux.jpg?l=2&amp;h=3">"#;
        assert_eq!(
            photos_de_la_page(html, PAGE),
            [
                "https://exemple.fr/une.jpg",
                "https://exemple.fr/voyage/deux.jpg?l=2&h=3",
                "https://exemple.fr/voyage/g,1.jpg",
                "https://cdn.exemple.fr:8443/quatre.webp",
            ]
        );
    }

    #[test]
    fn choix_523_ni_icone_ni_dessin_ni_page_sans_fin() {
        let html = r#"<img src="a.svg"><img src="b.png" width="16" height="400"><img src="c.jpg" height="24">
            <img><img src=""><img src="javascript:alert(1)"><img src="grande.jpg" width="800"><img src="coupee.jpg""#;
        assert_eq!(
            photos_de_la_page(html, PAGE),
            ["https://exemple.fr/voyage/grande.jpg"]
        );
        let mille: String = (0..1000).map(|i| format!("<img src='{i}.jpg'>")).collect();
        assert_eq!(photos_de_la_page(&mille, PAGE).len(), PHOTOS_MAX);
        assert!(assez_grande((120, 900)) && !assez_grande((119, 900)) && !assez_grande((900, 1)));
    }
}
