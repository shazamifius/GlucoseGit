//! **Ce qu'un dépôt Wayland apporte**, une fois lâché sur la fenêtre — la même [`Moisson`] que le
//! pont de Windows ([`super::super::depot_windows`]), dans le même ordre, du plus sûr au plus
//! pauvre :
//!
//! 1. **un lot de Glucose** (`application/x-glucose-lot`) — un bloc glissé d'un autre Glucose ;
//! 2. **des fichiers** (`text/uri-list`) — Nautilus, Dolphin, un bureau ; ou ceux d'un éditeur ([`editeur`]) ;
//! 3. **l'image elle-même** — `image/png`, puis tout `image/*` (Firefox), ou un fichier nommé,
//!    `application/octet-stream;name="chat.jpg"` (Chromium) : elle se pose tout de suite, et une plus
//!    grande prend sa place si le site en donne une ([`super::super::rapatrier::ameliorer`]) ;
//! 4. **l'adresse seule** — une page qui ne livre rien d'autre (un lien, Pinterest) : elle part se
//!    faire rapatrier ([`super::super::rapatrier`]), et se pose en lien si rien ne vient.
//!
//! Le HTML du dépôt dit où sont l'image et ses plus grandes tailles ([`super::super::sources::image_du_fragment`]) ;
//! le lien, lui, mène souvent à une page.
//!
//! Tout ici est pur : `lire` est le seul accès au monde, et les épreuves le simulent.

use super::super::moisson::{adresses_dans, Moisson, Recu};
use super::super::selection_unix::{lire_la_liste, LISTE_D_URI, LOT, PNG, TEXTES};
use super::super::sources::{candidats_du_depot, image_du_fragment, Candidat};
use crate::dimensions::dimensions_des_octets;

mod editeur;

/// Les types d'image que le décodeur sait lire, dans l'ordre où on les préfère : le PNG est sans
/// perte, et c'est ce que les navigateurs donnent d'abord.
const IMAGES: [&str; 6] = [
    PNG,
    "image/webp",
    "image/jpeg",
    "image/gif",
    "image/bmp",
    "image/x-bmp",
];

/// L'adresse d'un lien glissé de Firefox : l'URL, puis son titre, en UTF-16.
const LIEN_DE_FIREFOX: &str = "text/x-moz-url";

/// La balise d'une image glissée, telle que la page l'a écrite.
const HTML: &str = "text/html";

/// Un fichier que Chromium livre avec le glisser : ses octets, et son nom après.
const FICHIER_DE_CHROMIUM: &str = "application/octet-stream;name=";

/// **Le type qu'on accepte à l'entrée d'un glisser** : il dit à l'application d'où l'on glisse que
/// Glucose prendra quelque chose — son curseur le montre. Rien, si rien n'est posable.
pub(super) fn type_accepte(offerts: &[String]) -> Option<&String> {
    let preferes = [LOT, LISTE_D_URI]
        .into_iter()
        .chain(IMAGES)
        .chain([LIEN_DE_FIREFOX])
        .chain(TEXTES)
        .chain([editeur::DONNEES_DE_CHROMIUM]);
    preferes
        .into_iter()
        .find_map(|t| offerts.iter().find(|o| o.as_str() == t))
}

/// **La moisson d'un dépôt**, et ce qu'il faut essayer pour avoir l'image, ou une plus grande.
///
/// `lire` rend les octets d'un type offert — ou rien, s'il n'est pas venu.
pub(super) fn recolter(
    offerts: &[String],
    mut lire: impl FnMut(&str) -> Option<Vec<u8>>,
) -> (Moisson, Vec<Candidat>) {
    // Un glisser parti de ce Glucose ne se dépose pas ici, même si un compositeur le lâche alors
    // qu'on l'a refusé à l'entrée : les nœuds n'ont pas bougé, et les recoller les doublerait.
    if super::vient_d_ici(offerts) {
        return (Moisson::default(), Vec::new());
    }
    let offert = |t: &str| offerts.iter().any(|o| o == t);
    let mut moisson = Moisson::default();
    if offert(LOT) {
        moisson.lot = lire(LOT);
        if moisson.lot.is_some() {
            return (moisson, Vec::new());
        }
    }
    let mut adresses = Vec::new();
    if offert(LISTE_D_URI) {
        if let Some(liste) = lire(LISTE_D_URI) {
            let (chemins, web) = lire_la_liste(&String::from_utf8_lossy(&liste));
            moisson.chemins = chemins.into_iter().filter(|c| c.exists()).collect();
            adresses = web;
        }
    } else {
        let chemins = editeur::fichiers(offerts, &mut lire);
        moisson.chemins = chemins.into_iter().filter(|c| c.exists()).collect();
    }
    if !moisson.chemins.is_empty() {
        return (moisson, Vec::new());
    }
    moisson.recus.extend(image_livree(offerts, &mut lire));
    if adresses.is_empty() {
        let texte = [LIEN_DE_FIREFOX]
            .into_iter()
            .chain(TEXTES)
            .find(|t| offert(t));
        if let Some(octets) = texte.and_then(&mut lire) {
            adresses = adresses_dans(&octets);
        }
    }
    let html = offert(HTML).then(|| lire(HTML)).flatten();
    let images = html.map_or_else(Vec::new, |h| image_du_fragment(&texte_de(&h)));
    let mut essais = candidats_du_depot(&images, &adresses);
    moisson.echec = editeur::refus(offerts, &mut lire).map(str::to_string);
    moisson.origine = adresses.first().cloned();
    if moisson.recus.is_empty() {
        // Rien ne viendra peut-être : le lien reste, visible et suivable.
        moisson.liens.extend(adresses.into_iter().next());
    } else {
        // L'image est là : une page n'en annoncerait qu'une autre, la sienne.
        essais.retain(|c| matches!(c, Candidat::Image(_)));
    }
    (moisson, essais)
}

/// **L'image que le navigateur livre avec le glisser**, si Glucose sait la lire.
fn image_livree(
    offerts: &[String],
    lire: &mut impl FnMut(&str) -> Option<Vec<u8>>,
) -> Option<Recu> {
    let connue = IMAGES
        .into_iter()
        .find(|t| offerts.iter().any(|o| o == t))
        .map(|t| (t, nom_de(t)));
    let (t, nom) = connue.or_else(|| {
        offerts.iter().find_map(|o| {
            let nom = o.strip_prefix(FICHIER_DE_CHROMIUM)?;
            Some((o.as_str(), nom.trim_matches('"').to_string()))
        })
    })?;
    let octets = lire(t)?;
    dimensions_des_octets(&octets)?;
    Recu::nouveau(&nom, octets)
}

/// Ce qu'un navigateur a livré, quand `GLUCOSE_DEPOT` le demande : c'est ainsi que se prennent les données exactes que
/// les épreuves rejouent.
pub(super) fn dire_ce_qui_vient(t: &str, octets: Option<&[u8]>) {
    if std::env::var_os("GLUCOSE_DEPOT").is_none() {
        return;
    }
    let octets = octets.unwrap_or_default();
    let dit = if t.starts_with("text/") {
        texte_de(octets)
    } else {
        String::new()
    };
    crate::dire!("[Glucose] depot : {t}, {} octets {dit}", octets.len());
}

/// Un texte en UTF-8, ou en UTF-16 : Firefox l'écrit ainsi, et la moitié de ses octets sont nuls.
fn texte_de(octets: &[u8]) -> String {
    if !octets.contains(&0) {
        return String::from_utf8_lossy(octets).into_owned();
    }
    let (paires, _) = octets.as_chunks::<2>();
    let larges: Vec<u16> = paires.iter().map(|p| u16::from_le_bytes(*p)).collect();
    String::from_utf16_lossy(&larges)
        .trim_start_matches('\u{feff}')
        .to_string()
}

/// Le nom d'une image livrée sans nom : `depose` et l'extension de son type — `drop` lit de toute
/// façon l'en-tête, jamais l'extension.
fn nom_de(type_image: &str) -> String {
    let extension = type_image.rsplit(['/', '-']).next().unwrap_or("png");
    format!("depose.{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Un vrai PNG, d'un pixel.
    fn png() -> Vec<u8> {
        let pixel = tiny_skia::Pixmap::new(1, 1).expect("un pixel");
        pixel.encode_png().expect("un png")
    }

    /// Une application qui offre ces types, et livre ces octets.
    fn offre(types: &[(&str, &[u8])]) -> (Vec<String>, HashMap<String, Vec<u8>>) {
        let offerts = types.iter().map(|(t, _)| t.to_string()).collect();
        let octets = types
            .iter()
            .map(|(t, o)| (t.to_string(), o.to_vec()))
            .collect();
        (offerts, octets)
    }

    fn recolter_de(types: &[(&str, &[u8])]) -> (Moisson, Vec<Candidat>, Vec<String>) {
        let (offerts, octets) = offre(types);
        let mut lus = Vec::new();
        let (moisson, adresses) = recolter(&offerts, |t| {
            lus.push(t.to_string());
            octets.get(t).cloned()
        });
        (moisson, adresses, lus)
    }

    /// **Un lot d'un autre Glucose passe avant tout**, et rien d'autre n'est lu.
    #[test]
    fn test_un_lot_passe_avant_tout() {
        let (m, a, lus) = recolter_de(&[(LISTE_D_URI, b"file:///tmp\r\n"), (LOT, b"lot")]);
        assert_eq!(m.lot.as_deref(), Some(b"lot".as_slice()));
        assert!(m.chemins.is_empty() && a.is_empty());
        assert_eq!(lus, vec![LOT.to_string()]);
    }

    /// **Les fichiers de Nautilus se posent**, seulement ceux qui existent ; une image offerte
    /// à côté ne se lit pas en double.
    #[test]
    fn test_des_fichiers_se_posent_sans_leur_image() {
        let ici = std::env::temp_dir();
        let liste = format!(
            "{}\r\nfile:///n/existe/pas\r\n",
            super::super::super::selection_unix::uri_de(&ici)
        );
        let (m, a, lus) = recolter_de(&[(LISTE_D_URI, liste.as_bytes()), (PNG, b"png")]);
        assert_eq!(m.chemins, vec![ici]);
        assert!(m.recus.is_empty() && a.is_empty());
        assert!(!lus.contains(&PNG.to_string()), "{lus:?}");
    }

    /// **Un glisser parti de ce Glucose ne se moissonne pas**, même lâché sur sa fenêtre : rien
    /// n'est lu, rien ne se pose — les nœuds glissés y sont encore.
    #[test]
    fn test_un_glisser_parti_d_ici_ne_se_moissonne_pas() {
        let marque = format!("{};n={}.1", super::super::MARQUE, std::process::id());
        let (m, a, lus) = recolter_de(&[(LOT, b"lot"), (marque.as_str(), b"")]);
        assert!(m.est_vide() && a.is_empty());
        assert!(lus.is_empty(), "{lus:?}");
    }

    /// **Une image glissée d'une page arrive en octets**, et son adresse ne part pas se faire
    /// rapatrier : l'image est déjà là.
    #[test]
    fn test_une_image_d_une_page_arrive_en_octets() {
        let (m, a, _) = recolter_de(&[
            (LISTE_D_URI, b"https://ex.org/page\r\n"),
            ("image/png", &png()),
        ]);
        assert_eq!(m.recus.len(), 1);
        assert_eq!(m.recus[0].nom, "depose.png");
        assert!(
            a.is_empty(),
            "l'image est là : sa page en annoncerait une autre"
        );
        assert!(m.liens.is_empty());
        assert_eq!(m.origine.as_deref(), Some("https://ex.org/page"));
    }

    /// **Ce que Firefox en livre** (le 22/12) : l'image en PNG, et sa balise dans son lien.
    #[test]
    fn glisser_464_la_meme_image_telle_que_firefox_la_livre() {
        let html = include_str!("wikipedia_par_firefox.html");
        let page = "https://commons.wikimedia.org/wiki/File:Chat.jpg?uselang=fr";
        let (m, essais, _) = recolter_de(&[
            (LISTE_D_URI, page.as_bytes()),
            ("image/png", &png()),
            (HTML, html.as_bytes()),
        ]);
        assert_eq!((m.recus.len(), m.origine.as_deref()), (1, Some(page)));
        let grande = "https://upload.wikimedia.org/wikipedia/commons/2/2d/";
        assert!(
            matches!(&essais[1], Candidat::Image(g) if g.starts_with(grande)),
            "{essais:?}"
        );
    }

    /// **Ce que Brave livre d'une image de Wikipédia**, tel quel (le 22/12) : le lien mène à la page du fichier, et
    /// seule la balise dit où est la grande.
    #[test]
    fn glisser_462_une_image_de_wikipedia_telle_que_brave_la_livre() {
        let page = "https://commons.wikimedia.org/wiki/File:Exemple_de_races_de_chats_pr%C3%A9sentes_sur_Terre.jpg?uselang=fr";
        let html = include_str!("wikipedia_par_brave.html");
        let (m, essais, lus) = recolter_de(&[
            (LIEN_DE_FIREFOX, page.as_bytes()),
            (HTML, html.as_bytes()),
            ("text/plain", page.as_bytes()),
            (
                "application/octet-stream;name=\"Exemple_de_races_de_chats.jpg\"",
                &png(),
            ),
        ]);
        assert_eq!(m.recus[0].nom, "Exemple_de_races_de_chats.jpg");
        assert_eq!(m.origine.as_deref(), Some(page));
        assert!(!lus.contains(&"text/plain".to_string()));
        let grande = "https://upload.wikimedia.org/wikipedia/commons/2/2d/";
        assert!(
            matches!(&essais[..], [Candidat::Image(p), Candidat::Image(g), Candidat::Image(v)]
            if p == page && g.starts_with(grande) && v.contains("/330px-")),
            "{essais:?}"
        );
    }

    /// **Une adresse seule part se faire rapatrier** — un lien de Firefox en UTF-16 aussi.
    #[test]
    fn test_une_adresse_seule_se_rapatrie() {
        let (m, a, _) = recolter_de(&[(LISTE_D_URI, b"https://ex.org/page\r\n")]);
        let page = "https://ex.org/page".to_string();
        assert_eq!(
            m.liens,
            std::slice::from_ref(&page),
            "le lien reste, si rien ne vient"
        );
        assert_eq!(a, [Candidat::Page(page)]);

        let large: Vec<u8> = "https://ex.org/x\ntitre"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let (_, a, _) = recolter_de(&[(LIEN_DE_FIREFOX, &large)]);
        assert_eq!(a, [Candidat::Page("https://ex.org/x".into())]);
    }

    /// **Le type accepté à l'entrée suit le même ordre** que la récolte, et rien n'est accepté
    /// de ce qu'on ne sait pas poser.
    #[test]
    fn test_le_type_accepte_suit_l_ordre_de_la_recolte() {
        let types = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let pris = |t: &[&str]| type_accepte(&types(t)).cloned();
        assert_eq!(
            pris(&["text/html", PNG, LISTE_D_URI]),
            Some(LISTE_D_URI.into())
        );
        assert_eq!(
            pris(&["text/html", "image/webp"]),
            Some("image/webp".into())
        );
        assert_eq!(pris(&["text/html", "application/x-truc"]), None);
    }
}
