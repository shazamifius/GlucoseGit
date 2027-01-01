//! **Un tableau de Pinterest, lu dans le flux que Pinterest en publie** : ses épingles les plus récentes, chacune avec
//! son image et sa page.
//!
//! Tout tableau public a le sien, à son adresse suivie de `.rss`, sans compte ni clé. Un tableau secret n'en a pas : son
//! adresse se lit alors comme celle de n'importe quelle page. Pur : ce qui télécharge est ailleurs.

use super::{apercu::propre, decouper, Adresse};
use crate::plateforme::piste::Pas;

/// Ce qu'un tableau publie de lui-même.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Epingles {
    pub titre: Option<String>,
    pub epingles: Vec<Epingle>,
}

/// Une épingle : l'adresse de son image, et celle de sa page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Epingle {
    pub image: String,
    pub page: Option<String>,
}

/// **Le flux du tableau que désigne cette adresse**, ou rien si ce n'en est pas une : un site de Pinterest, puis
/// exactement quelqu'un et son tableau. Il se demande toujours au même serveur, quel que soit le pays de l'adresse.
pub fn flux_des_epingles(url: &str) -> Option<String> {
    flux_de(&decouper(url)?)
}

/// **L'adresse courte que donne l'application du téléphone** (`pin.it/…`) ?
pub fn est_un_raccourci_d_epingles(url: &str) -> bool {
    decouper(url).is_some_and(|a| a.hote.eq_ignore_ascii_case("pin.it"))
}

/// **Cette adresse est-elle chez Pinterest** : une épingle, un tableau, ou l'adresse courte que donne son application ?
pub fn est_chez_pinterest(url: &str) -> bool {
    est_un_raccourci_d_epingles(url) || decouper(url).is_some_and(|a| est_pinterest(&a.hote))
}

/// **Ce que vaut une adresse sur le chemin d'un raccourci** : le flux du tableau où il mène ; ou l'un des deux serveurs de
/// Pinterest qui renvoient ailleurs. Toute autre adresse ne se demande pas : une épingle, un autre site.
pub fn au_bout_du_raccourci(a: &Adresse) -> Pas<String> {
    if let Some(flux) = flux_de(a) {
        return Pas::Arrive(flux);
    }
    let hote = a.hote.to_ascii_lowercase();
    let renvoie = hote == "pin.it"
        || (hote == "api.pinterest.com" && a.chemin.starts_with("/url_shortener/"));
    match renvoie {
        true => Pas::Demander,
        false => Pas::Assez,
    }
}

fn flux_de(a: &Adresse) -> Option<String> {
    if !est_pinterest(&a.hote) || a.hote.to_ascii_lowercase().starts_with("api.") {
        return None;
    }
    let chemin = a.chemin.split(['?', '#']).next()?;
    let mut morceaux = chemin.split('/').filter(|m| !m.is_empty());
    let (qui, tableau) = (morceaux.next()?, morceaux.next()?);
    // `/pin/123` est une épingle ; `/quelqu-un/_saved`, un onglet de son profil.
    if morceaux.next().is_some() || qui == "pin" || tableau.starts_with('_') {
        return None;
    }
    let tableau = tableau.strip_suffix(".rss").unwrap_or(tableau);
    Some(format!("https://www.pinterest.com/{qui}/{tableau}.rss"))
}

/// `pinterest.fr`, `www.pinterest.com`, `fr.pinterest.com`, `pinterest.co.uk` : le nom, au plus un sous-domaine devant,
/// et derrière lui un pays ou `com`.
fn est_pinterest(hote: &str) -> bool {
    let hote = hote.to_ascii_lowercase();
    let mut noms = hote.split('.').peekable();
    if noms.peek() != Some(&"pinterest") {
        noms.next();
    }
    let fin: Vec<&str> = noms.skip_while(|n| *n == "pinterest").collect();
    hote.split('.').take(2).any(|n| n == "pinterest")
        && (1..=2).contains(&fin.len())
        && fin.iter().all(|n| (2..=3).contains(&n.len()))
}

/// **Les épingles de ce flux**, de la plus récente à la plus ancienne — ou rien, s'il n'en porte aucune. L'image est
/// dans la description de chaque épingle, en HTML échappé ; une épingle sans image se saute.
pub fn epingles_du_flux(xml: &str) -> Option<Epingles> {
    let mut parts = xml.split("<item>");
    let titre = balise(parts.next()?, "title");
    let epingles: Vec<Epingle> = parts
        .filter_map(|item| {
            let debut = item.find("https://i.pinimg.com/")?;
            let image = &item[debut..];
            let fin = image
                .find(['&', '"', '\'', '<', '>', ' '])
                .unwrap_or(image.len());
            Some(Epingle {
                image: image[..fin].to_string(),
                page: balise(item, "link").filter(|l| decouper(l).is_some()),
            })
        })
        .collect();
    (!epingles.is_empty()).then_some(Epingles { titre, epingles })
}

/// Ce que dit la première balise de ce nom, ses entités rendues à leurs signes.
fn balise(xml: &str, nom: &str) -> Option<String> {
    let debut = xml.find(&format!("<{nom}>"))? + nom.len() + 2;
    let fin = debut + xml[debut..].find(&format!("</{nom}>"))?;
    Some(propre(&xml[debut..fin])).filter(|t| !t.is_empty())
}

#[cfg(test)]
#[path = "epingles_tests.rs"]
mod tests;
