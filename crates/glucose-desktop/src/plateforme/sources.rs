//! **D'où rapatrier l'image qu'on a déposée**, dans sa meilleure qualité (DEPOT-WEB-4).
//!
//! # Pourquoi ce module existe
//!
//! Glisser une épingle depuis Pinterest n'apporte presque jamais l'image : dix dépôts sur dix
//! de la session du 23/09 n'en portaient aucune. Ils portaient, au mieux, **des adresses** —
//! le lien de l'épingle, un fragment HTML où la vignette paraît, des données que la page a
//! posées elle-même. L'utilisateur a tranché : *« l'objectif ultime de Glucose, c'est qu'il
//! puisse complètement télécharger depuis Internet de lui-même »*. Et il veut l'image **dans
//! sa qualité optimale**.
//!
//! # Ce que Pinterest sert, et ce qu'il garde
//!
//! Pinterest ne montre que des copies réduites — 236, 474, 564 ou 736 pixels de large — mais
//! garde l'original sur le même serveur, sous le même chemin, avec `originals` à la place de
//! la taille : `i.pinimg.com/236x/aa/bb/cc/h.jpg` → `i.pinimg.com/originals/aa/bb/cc/h.jpg`.
//! Les outils libres qui récupèrent la pleine résolution font exactement cela, et **vérifient**
//! que l'original répond : il manque parfois, et l'extension de l'original peut différer. On
//! essaie donc, dans l'ordre, l'original puis la plus grande copie puis celle qu'on a reçue.
//!
//! # Pur, et c'est voulu
//!
//! Tout ce qui **décide** est ici : quelle adresse essayer d'abord, ce qu'une page annonce, si
//! des octets sont une image. Sans une ligne de Windows ni de réseau, testé partout. Le
//! téléchargement lui-même est une mécanique, et elle vit ailleurs.

mod apercu;
mod epingles;
mod fragment;
mod photos;

pub use apercu::{apercu_de_la_page, Apercu};
pub use epingles::est_chez_pinterest;
pub use epingles::{
    au_bout_du_raccourci, epingles_du_flux, est_un_raccourci_d_epingles, flux_des_epingles,
    Epingle, Epingles,
};
#[cfg_attr(not(windows), allow(unused_imports))]
pub use fragment::fragment_de_windows;
pub use fragment::image_du_fragment;
pub use photos::assez_grande;

/// Une adresse web, découpée comme un client HTTP en a besoin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adresse {
    /// `https` plutôt que `http`.
    pub securise: bool,
    /// Le nom du serveur, sans port.
    pub hote: String,
    /// Le port, explicite ou celui du schéma.
    pub port: u16,
    /// Le chemin et la requête, `/` au moins.
    pub chemin: String,
}

/// **Découpe une adresse `http` ou `https`**, et refuse tout le reste.
///
/// Un dépôt vient d'une page : `file://`, `javascript:` ou un schéma inconnu ne se téléchargent
/// pas, pour la même raison que [`crate::interactions::links`] refuse de les ouvrir.
pub fn decouper(url: &str) -> Option<Adresse> {
    let url = url.trim();
    let (securise, reste) = match url.strip_prefix("https://") {
        Some(r) => (true, r),
        None => (false, url.strip_prefix("http://")?),
    };
    let fin_hote = reste.find(['/', '?', '#']).unwrap_or(reste.len());
    let (autorite, chemin) = reste.split_at(fin_hote);
    // Un identifiant dans l'adresse (`utilisateur@hote`) n'a rien à y faire, et un antislash, que les navigateurs
    // lisent comme une barre, la ferait mener ailleurs que là où elle le dit.
    let trompeur = |c: char| "@\\".contains(c) || c.is_control() || c.is_whitespace();
    if autorite.is_empty() || autorite.contains(trompeur) {
        return None;
    }
    let (hote, port) = match autorite.rsplit_once(':') {
        // Les « : » d'une adresse entre crochets (`[::1]`) ne sont pas ceux d'un port.
        Some((h, p)) if !p.ends_with(']') => (h, p.parse().ok()?),
        _ => (autorite, if securise { 443 } else { 80 }),
    };
    if hote.is_empty() {
        return None;
    }
    let chemin = chemin.split('#').next().unwrap_or("");
    Some(Adresse {
        securise,
        hote: hote.to_ascii_lowercase(),
        port,
        chemin: if chemin.is_empty() || chemin.starts_with('?') {
            format!("/{chemin}")
        } else {
            chemin.to_string()
        },
    })
}

/// [`decouper`], ou la phrase d'une adresse refusée. **Elle ne la redit pas** : le journal la garde, et une adresse peut porter
/// un mot de passe — celles qui en portent un sont justement refusées (🐞 425).
pub fn lisible(url: &str) -> Result<Adresse, String> {
    decouper(url).ok_or_else(|| "adresse refusee".to_string())
}

/// **Où une redirection mène** : l'en-tête `Location` d'une réponse, lu depuis l'adresse qui l'a rendue — entier, ou
/// relatif au schéma, au serveur ou au dossier de celle-ci.
pub fn suite(de: &Adresse, vers: &str) -> Option<Adresse> {
    let vers = vers.trim();
    let schema = if de.securise { "https" } else { "http" };
    if vers.starts_with("//") {
        return decouper(&format!("{schema}:{vers}"));
    }
    let fin = vers.find(['/', '?', '#']).unwrap_or(vers.len());
    if vers[..fin].contains(':') {
        return decouper(vers);
    }
    let sans_requete = de.chemin.split('?').next().unwrap_or("/");
    let chemin = if vers.starts_with('/') {
        vers.to_string()
    } else if vers.starts_with('?') {
        format!("{sans_requete}{vers}")
    } else {
        let dossier = sans_requete.rfind('/').map_or("/", |i| &sans_requete[..=i]);
        format!("{dossier}{vers}")
    };
    decouper(&format!("{schema}://{}:{}{chemin}", de.hote, de.port))
}

/// Ce qu'on essaie de télécharger, et ce qu'on en attend.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Candidat {
    /// Une adresse qui devrait rendre les octets d'une image.
    Image(String),
    /// Une page, qui annonce son image quelque part dans son HTML.
    Page(String),
}

/// **Les adresses à essayer, de la meilleure qualité à la moins bonne**, sans doublon.
///
/// D'abord les images de Pinterest, chacune déclinée de l'original à la copie reçue ; puis les
/// autres adresses qui désignent une image ; puis les pages. Une page coûte un aller-retour de
/// plus et n'annonce souvent qu'une copie : elle vient en dernier recours.
pub fn candidats(adresses: &[String]) -> Vec<Candidat> {
    let mut images = Vec::new();
    let mut autres_images = Vec::new();
    let mut pages = Vec::new();
    for a in adresses {
        if decouper(a).is_none() {
            continue;
        }
        if let Some(variantes) = variantes_pinterest(a) {
            images.extend(variantes);
        } else if designe_une_image(a) {
            autres_images.push(a.clone());
        } else {
            pages.push(a.clone());
        }
    }
    let mut vus = std::collections::HashSet::new();
    images
        .into_iter()
        .chain(autres_images)
        .map(Candidat::Image)
        .chain(pages.into_iter().map(Candidat::Page))
        .filter(|c| {
            vus.insert(match c {
                Candidat::Image(u) | Candidat::Page(u) => u.clone(),
            })
        })
        .collect()
}

/// **Ce qu'il faut essayer pour une image glissée** (fiche 462) : ce que désigne son lien, puis `images`, les adresses
/// que sa balise en donne — des images à coup sûr, même sans extension —, puis les pages. Une image sans lien se glisse
/// avec sa propre adresse pour lien, souvent la petite : elle garde alors sa place parmi les tailles (fiche 466).
pub fn candidats_du_depot(images: &[String], liens: &[String]) -> Vec<Candidat> {
    let ailleurs = liens.iter().filter(|l| !images.contains(l));
    let adresses: Vec<String> = ailleurs.chain(images).cloned().collect();
    let mut v: Vec<Candidat> = candidats(&adresses)
        .into_iter()
        .map(|c| match c {
            Candidat::Page(u) if images.contains(&u) => Candidat::Image(u),
            c => c,
        })
        .collect();
    v.sort_by_key(|c| matches!(c, Candidat::Page(_)));
    v
}

/// **Une image de Pinterest, de l'original à la copie reçue** — ou rien si ce n'en est pas une.
///
/// Le premier segment du chemin est la taille (`236x`, `736x`, `originals`, `75x75_RS`…) ; le
/// reste désigne l'image. L'original peut porter une autre extension que la copie — un PNG
/// réduit en JPEG —, d'où les deux essais avant la plus grande copie.
pub fn variantes_pinterest(url: &str) -> Option<Vec<String>> {
    let a = decouper(url)?;
    if a.hote != "i.pinimg.com" {
        return None;
    }
    let chemin = a.chemin.trim_start_matches('/');
    let (_taille, reste) = chemin.split_once('/')?;
    let base = "https://i.pinimg.com";
    let mut v = vec![format!("{base}/originals/{reste}")];
    if let Some((sans_ext, ext)) = reste.rsplit_once('.') {
        for autre in ["png", "jpg", "webp", "gif"] {
            if !ext.eq_ignore_ascii_case(autre) {
                v.push(format!("{base}/originals/{sans_ext}.{autre}"));
            }
        }
    }
    v.push(format!("{base}/736x/{reste}"));
    v.push(url.trim().to_string());
    Some(v)
}

/// **Ce qui fait d'adresses différentes la même image** : chez Pinterest, le chemin sans la
/// taille ni l'extension — l'original, la grande copie et la reçue en sont des variantes ;
/// ailleurs, l'adresse elle-même. C'est ce qui permet de faire courir les variantes ensemble
/// sans jamais mêler deux images.
pub fn famille(url: &str) -> String {
    let Some(a) = decouper(url).filter(|a| a.hote == "i.pinimg.com") else {
        return url.trim().to_string();
    };
    let chemin = a.chemin.trim_start_matches('/');
    let reste = chemin.split_once('/').map_or(chemin, |(_, r)| r);
    reste
        .rsplit_once('.')
        .map_or(reste, |(sans, _)| sans)
        .to_string()
}

/// Cette adresse désigne-t-elle une image, à en croire son chemin ?
fn designe_une_image(url: &str) -> bool {
    let Some(a) = decouper(url) else {
        return false;
    };
    let chemin = a
        .chemin
        .split('?')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    [".jpg", ".jpeg", ".png", ".webp", ".gif", ".avif", ".bmp"]
        .iter()
        .any(|e| chemin.ends_with(e))
}

/// **L'image qu'une page déclare comme la sienne** : `og:image`, puis `twitter:image`.
///
/// # Ce que la première version faisait, et l'image qu'elle a rapportée
///
/// Elle faisait passer devant **toutes** les adresses de `i.pinimg.com` trouvées dans la page,
/// en raisonnant qu'elles menaient à l'original. Sur la première épingle réelle essayée, elle a
/// rapporté une icône en dégradé : une page d'épingle en porte des dizaines — icônes, avatars,
/// épingles voisines —, et rien ne dit laquelle est la bonne. Le journal disait « image
/// rapatriée » ; c'est en la **regardant** qu'on a vu que ce n'était pas elle.
///
/// Seule la page sait laquelle est la sienne, et elle le déclare dans ses balises d'aperçu. Sur
/// Pinterest c'est une copie de 736 pixels, que [`candidats`] décline ensuite jusqu'à
/// l'original — sous le même chemin, donc la même image.
pub fn images_de_la_page(html: &str) -> Vec<String> {
    let mut trouvees = declarees(html, "og:image");
    for autre in declarees(html, "twitter:image") {
        if !trouvees.contains(&autre) {
            trouvees.push(autre);
        }
    }
    trouvees
}

/// Les images que ces balises déclarent, chacune une fois.
fn declarees(html: &str, propriete: &str) -> Vec<String> {
    let mut trouvees = Vec::new();
    for (i, _) in html.match_indices(propriete) {
        let debut = html[..i].rfind('<').unwrap_or(0);
        let fin = html[i..].find('>').map_or(html.len(), |f| i + f);
        // `og:image:width` porte aussi le nom : seul un contenu qui est une adresse compte.
        if let Some(contenu) = attribut(&html[debut..fin], "content") {
            if decouper(&contenu).is_some() && !trouvees.contains(&contenu) {
                trouvees.push(contenu);
            }
        }
    }
    trouvees
}

/// **Les images qu'une page annonce, prêtes à essayer** : chacune déclinée comme ses pareilles
/// ([`variantes_pinterest`]), et toutes tenues pour des images — même sans extension, que
/// [`candidats`] prendrait pour des pages : la page les a déclarées comme telles, et
/// `rapatrier_l_image` vérifie les octets qui reviennent (fiche 202).
pub fn images_annoncees(html: &str) -> Vec<Candidat> {
    let mut v = Vec::new();
    for c in images_de_la_page(html).into_iter().flat_map(en_images) {
        if !v.contains(&c) {
            v.push(c);
        }
    }
    v
}

/// Les variantes d'une adresse qu'on sait être celle d'une image, à essayer dans l'ordre.
pub fn en_images(url: String) -> Vec<Candidat> {
    let variantes = variantes_pinterest(&url).unwrap_or_else(|| vec![url]);
    variantes.into_iter().map(Candidat::Image).collect()
}

/// La valeur d'un attribut dans une balise, entre guillemets doubles ou simples.
fn attribut(balise: &str, nom: &str) -> Option<String> {
    // Précédé d'un blanc : `data-src` porte aussi le nom de `src`.
    let (i, _) = balise
        .match_indices(&format!("{nom}="))
        .find(|(i, _)| balise[..*i].ends_with(char::is_whitespace))?;
    let i = i + nom.len() + 1;
    let guillemet = balise[i..].chars().next()?;
    if guillemet != '"' && guillemet != '\'' {
        return None;
    }
    let debut = i + 1;
    let fin = balise[debut..].find(guillemet)? + debut;
    Some(balise[debut..fin].replace("&amp;", "&"))
}

/// **Ces octets sont-ils une image**, à en croire leur signature ?
///
/// Un serveur qui refuse répond souvent `200` avec une page d'erreur en HTML : l'écrire en
/// `.jpg` poserait une image cassée. On ne garde que ce qui commence comme une image — PNG,
/// JPEG, GIF, WebP, BMP, ou la famille HEIF qui porte l'AVIF.
pub fn est_une_image(octets: &[u8]) -> bool {
    octets.starts_with(b"\x89PNG\r\n\x1a\n")
        || octets.starts_with(&[0xFF, 0xD8, 0xFF])
        || octets.starts_with(b"GIF87a")
        || octets.starts_with(b"GIF89a")
        || (octets.len() >= 12 && &octets[..4] == b"RIFF" && &octets[8..12] == b"WEBP")
        || octets.starts_with(b"BM")
        || (octets.len() >= 12 && &octets[4..8] == b"ftyp")
}

/// Le nom à donner au fichier rapatrié : le dernier segment de son chemin.
pub fn nom_pour(url: &str) -> String {
    decouper(url)
        .and_then(|a| {
            a.chemin
                .split('?')
                .next()
                .and_then(|c| c.rsplit('/').next())
                .filter(|n| !n.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "image".to_string())
}

#[cfg(test)]
mod tests;
