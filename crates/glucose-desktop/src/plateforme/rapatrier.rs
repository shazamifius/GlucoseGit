//! **Rapatrier l'image d'un dépôt qui n'a apporté que des adresses** (DEPOT-WEB-4).
//!
//! Le pont de dépôt récolte ce que le navigateur donne. Quand ce ne sont que des adresses —
//! le cas de Pinterest, dix fois sur dix —, ce module essaie les candidats de
//! [`super::sources`] dans l'ordre, de l'original à la copie, **sur un fil à part** : un
//! téléchargement prend des centaines de millisecondes, et la charte interdit qu'une image
//! l'attende. Ce qu'il trouve rejoint la boucle d'images par le **même canal** que tout
//! dépôt, et s'y pose exactement comme un fichier glissé depuis l'explorateur.
//!
//! S'il ne trouve rien, le dépôt retombe sur ce qu'il portait : la vignette que la page avait
//! posée, ou le lien qu'on peut suivre. Un repli visible vaut mieux qu'un geste sans effet.
//!
//! # Un repli qui se dit, et qui se rattrape (DEPOT-WEB-6)
//!
//! Le 07/10, six épingles glissées depuis Pinterest sont devenues six liens, nés à seize
//! secondes d'intervalle — le délai d'une étape, épuisé, puis le suivant. Les mêmes épingles se
//! rapatriaient en une seconde une heure plus tard : c'était le réseau de ce moment-là, pas
//! Pinterest. Mais rien ne l'avait dit, et un lien posé était une impasse.
//!
//! L'échec porte donc sa raison jusqu'au compte-rendu ([`Moisson::echec`]) et jusqu'à la
//! sortie, et [`relancer`] reprend la recherche pour un lien déjà posé — le clic droit
//! « Remplacer par l'image » de [`crate::interactions::depot_web`].

mod copie;
mod ensemble;
pub use copie::ameliorer;
pub use ensemble::photos_de;

use super::moisson::{Depot, Moisson, Recu, OCTETS_MAX};
use super::piste::Piste;
use super::politique::Sortie;
use super::sources::{self, Candidat};
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;

/// Le numéro du prochain rapatriement : ce qui relie une livraison à son annonce.
static PROCHAIN: AtomicU64 = AtomicU64::new(1);

/// Le numéro du prochain rapatriement, qu'une annonce et sa livraison partagent.
pub fn numero_suivant() -> u64 {
    PROCHAIN.fetch_add(1, Ordering::Relaxed)
}

/// **Annonce le rapatriement, puis cherche l'image de ces adresses sur un fil à part**, et
/// envoie ce qu'on a trouvé — ou le repli, avec la raison de s'y résoudre — par le canal des
/// dépôts.
///
/// L'annonce part **avant** le fil, depuis l'instant du lâcher : c'est elle qui fait paraître
/// le marqueur au point de dépôt pendant la seconde qu'il faut — mesurée à 0,8 à 1,4 s sur
/// trois épingles réelles, dont l'essentiel avant le premier octet de l'image.
///
/// `numero` est celui du geste : s'il s'est déjà annoncé, l'image va là où il l'a demandée.
pub fn rapatrier(
    numero: u64,
    file: Vec<Candidat>,
    repli: Moisson,
    (vers, reveil): (Sender<Depot>, super::Reveil),
) {
    let hote = Some(hote_de(&file));
    let ou = repli.ou;
    if vers.send(Depot::EnChemin { numero, ou, hote }).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let livrer = |depot: Depot| {
            if vers.send(depot).is_ok() {
                reveil();
            }
        };
        // **La première copie qui arrive se montre tout de suite** : l'original
        // d'une épingle peut mettre douze secondes quand une copie en met une demie.
        let mut montrer = |recu: Recu| {
            livrer(Depot::Pose {
                numero: Some(numero),
                moisson: Moisson {
                    apercu: Some(numero),
                    ..avec_l_image(&repli, recu)
                }
                .into(),
            });
        };
        let pages = file.iter().filter_map(|c| match c {
            Candidat::Page(url) => Some(url.as_str()),
            Candidat::Image(_) => None,
        });
        if let Some(moisson) = ensemble::epingles_de(pages) {
            return livrer(Depot::Pose {
                numero: Some(numero),
                moisson: Moisson { ou, ..moisson }.into(),
            });
        }
        // Toujours une livraison, même vide : c'est ce qui retire l'annonce. La fenêtre a pu
        // se fermer pendant le téléchargement, et ce n'est pas une panne.
        match chercher_parmi(file.into(), &Piste::neuve(), Some(&mut montrer)) {
            Ok(Arrivee::Nouvelle(recu)) => livrer(Depot::Pose {
                numero: Some(numero),
                moisson: avec_l_image(&repli, recu).into(),
            }),
            Ok(Arrivee::Meilleure(recu)) => livrer(Depot::Ameliore {
                numero,
                recu: Some(recu),
            }),
            Ok(Arrivee::DejaMontree) => livrer(Depot::Ameliore { numero, recu: None }),
            Err(raison) => livrer(Depot::Pose {
                numero: Some(numero),
                moisson: Moisson {
                    echec: Some(raison),
                    ..repli
                }
                .into(),
            }),
        }
    });
}

/// **Ce qu'un repli devient quand son image arrive** : elle, à la même place, sa page, et le titre
/// qui l'annonçait (PARTAGE-3) ; les liens, eux, ne se posent que sans elle.
fn avec_l_image(repli: &Moisson, recu: Recu) -> Moisson {
    Moisson {
        recus: vec![recu],
        ou: repli.ou,
        origine: repli.origine.clone(),
        texte: repli.texte.clone(),
        ..Moisson::default()
    }
}

/// **Ce qu'une recherche par étapes a rapporté.**
pub enum Arrivee {
    /// L'image, et rien n'en avait été montré.
    Nouvelle(Recu),
    /// Une copie a déjà été montrée ; voici l'original, qui prend sa place.
    Meilleure(Recu),
    /// La copie montrée était déjà la meilleure qui existe.
    DejaMontree,
}

/// Une recherche d'image : des adresses, et l'image rapatriée ou la raison de n'en pas avoir.
pub type Recherche = fn(&[String]) -> Result<Moisson, String>;

/// **Reprend la recherche de l'image d'un lien déjà posé**, sur un fil à part, et la livre par
/// `vers` sous ce `numero` — l'image, ou une moisson vide qui dit pourquoi (DEPOT-WEB-6).
///
/// La recherche est **reçue** plutôt qu'appelée : une épreuve passe la sienne, et aucune
/// n'atteint jamais le réseau.
pub fn relancer(
    adresses: Vec<String>,
    numero: u64,
    recherche: Recherche,
    (vers, reveil): (Sender<Depot>, Option<super::Reveil>),
) {
    std::thread::spawn(move || {
        let moisson = recherche(&adresses).unwrap_or_else(|raison| Moisson {
            echec: Some(raison),
            ..Moisson::default()
        });
        let pose = Depot::Pose {
            numero: Some(numero),
            moisson: moisson.into(),
        };
        if vers.send(pose).is_ok() {
            if let Some(reveil) = reveil {
                reveil();
            }
        }
    });
}

/// La recherche du réseau, sans point de dépôt : un lien relancé se remplace là où il est.
pub fn chercher_sur_le_reseau(adresses: &[String]) -> Result<Moisson, String> {
    chercher(adresses, None)
}

/// **La meilleure image de ces adresses**, d'un seul tenant — sans rien montrer avant : un lien
/// qu'on relance, un banc.
pub fn chercher(adresses: &[String], ou: Option<(f64, f64)>) -> Result<Moisson, String> {
    if let Some(moisson) = ensemble::epingles_de(adresses.iter().map(String::as_str)) {
        return Ok(Moisson { ou, ..moisson });
    }
    match chercher_par_etapes(adresses, None)? {
        Arrivee::Nouvelle(recu) | Arrivee::Meilleure(recu) => Ok(Moisson {
            recus: vec![recu],
            ou,
            ..Moisson::default()
        }),
        Arrivee::DejaMontree => unreachable!("rien n'a été montré"),
    }
}

/// **Essaie les candidats dans l'ordre, et rend la meilleure image rapatriée** — ou la raison
/// du dernier échec, précédée du site : c'est elle que l'utilisateur lira. Avec `montrer`, la
/// première copie qui arrive pendant que l'original se fait attendre lui est confiée.
///
/// Une adresse finie en `.jpg` peut mener à une page — celle d'un fichier de Wikimedia : elle se lit alors comme une
/// page, et une page qui se révèle être une image en est une.
///
/// Une page ne se lit qu'une fois, et les images qu'elle annonce passent **devant** les
/// autres pages ; les pages qu'elle cite ne se suivent pas — la recherche est donc finie.
pub fn chercher_par_etapes<'m>(
    adresses: &[String],
    montrer: Option<&mut (dyn FnMut(Recu) + 'm)>,
) -> Result<Arrivee, String> {
    let candidats = sources::candidats(adresses).into();
    chercher_parmi(candidats, &Piste::neuve(), montrer)
}

/// [`chercher_par_etapes`], ces candidats déjà rangés, tous venus d'`origine` : chacun en repart, et ce qu'une page
/// annonce suit la piste de cette page (🐞 220).
fn chercher_parmi<'m>(
    mut file: VecDeque<Candidat>,
    origine: &Piste,
    mut montrer: Option<&mut (dyn FnMut(Recu) + 'm)>,
) -> Result<Arrivee, String> {
    let mut raison = String::from("aucune adresse a essayer");
    let (depart, mut pages) = (std::time::Instant::now(), 0);
    // Celles du dépôt seules peuvent se révéler des pages : ce qu'une page annonce ne se suit pas.
    let mut deposees: HashSet<Candidat> = file.iter().cloned().collect();
    let mut piste = origine.fourche();
    while let Some(candidat) = file.pop_front() {
        if deposees.contains(&candidat) || matches!(candidat, Candidat::Page(_)) {
            piste = origine.fourche();
        }
        match candidat {
            Candidat::Image(url) => {
                // Les variantes d'une même image — l'original sous ses extensions, la grande
                // copie, la reçue — se suivent dans la file : elles courent ensemble.
                let mut groupe = vec![url];
                while let Some(Candidat::Image(suivante)) = file.front() {
                    if sources::famille(suivante) != sources::famille(&groupe[0]) {
                        break;
                    }
                    groupe.push(suivante.clone());
                    file.pop_front();
                }
                match course(groupe, &piste, montrer.as_deref_mut()) {
                    Ok((url, arrivee)) => {
                        let ms = depart.elapsed().as_millis();
                        crate::dire!("{}", image_venue(&url, ms, pages));
                        return Ok(arrivee);
                    }
                    Err((url, e)) => {
                        raison = du_site(&url, &e);
                        let image = Candidat::Image(url);
                        if e == PAS_UNE_IMAGE && deposees.remove(&image) {
                            let Candidat::Image(url) = image else {
                                continue;
                            };
                            file.push_front(Candidat::Page(url));
                        }
                    }
                }
            }
            Candidat::Page(url) => {
                pages += 1;
                let html = match prendre(&url, &piste) {
                    Ok(octets) if sources::est_une_image(&octets) => {
                        return Recu::nouveau(&sources::nom_pour(&url), octets)
                            .map(Arrivee::Nouvelle)
                            .ok_or_else(|| "une image vide".into());
                    }
                    Ok(octets) => String::from_utf8_lossy(&octets).into_owned(),
                    Err(e) => {
                        dire(&url, &e);
                        raison = du_site(&url, &e);
                        continue;
                    }
                };
                let annoncees = sources::images_annoncees(&html);
                if annoncees.is_empty() {
                    raison = du_site(&url, "la page n'annonce aucune image");
                }
                for image in annoncees.into_iter().rev() {
                    file.push_front(image);
                }
            }
        }
    }
    // **Toujours dit**, et plus seulement sous l'instrument : c'est la ligne qui aurait dit, le
    // 07/10, que le réseau ne répondait pas.
    crate::dire_erreur!("[Glucose] depot : aucune image rapatriee -- {raison}");
    Err(raison)
}

/// **La page d'une adresse collée** : ce qu'elle dit d'elle-même, et l'image
/// qu'elle déclare comme la sienne, rapatriée — ou l'image elle-même, si l'adresse en est une.
///
/// La page se lit **une fois** : son HTML donne et l'aperçu et l'image. Une page qui ne
/// répond pas est un échec, et le lien reste ; une page qui répond sans image est une page
/// quand même — son titre et son adresse, comme une IA qui la pose sans capture.
pub fn chercher_la_page(adresses: &[String]) -> Result<Moisson, String> {
    let adresse = adresses.first().ok_or("aucune adresse a essayer")?;
    if let Some(moisson) = ensemble::epingles_de([adresse.as_str()]) {
        return Ok(moisson);
    }
    let piste = Piste::neuve();
    let octets = prendre(adresse, &piste).map_err(|e| {
        // Toujours dit, comme l'image qui ne vient pas : le message à l'écran s'efface.
        let raison = du_site(adresse, &e);
        crate::dire_erreur!("[Glucose] page : {raison}");
        raison
    })?;
    page_de(adresse, octets, |file| {
        match chercher_parmi(file, &piste, None) {
            Ok(Arrivee::Nouvelle(recu) | Arrivee::Meilleure(recu)) => Some(recu),
            _ => None,
        }
    })
}

/// **Ce que ces octets font d'une adresse collée**, l'image cherchée par `image` — à part du
/// réseau, pour qu'une épreuve la tienne.
fn page_de(
    adresse: &str,
    octets: Vec<u8>,
    image: impl FnOnce(VecDeque<Candidat>) -> Option<Recu>,
) -> Result<Moisson, String> {
    if sources::est_une_image(&octets) {
        let recu = Recu::nouveau(&sources::nom_pour(adresse), octets).ok_or("une image vide")?;
        return Ok(Moisson {
            recus: vec![recu],
            ..Moisson::default()
        });
    }
    let html = String::from_utf8_lossy(&octets);
    let annoncees = sources::images_annoncees(&html);
    let annoncee = !annoncees.is_empty();
    let recu = annoncee.then(|| image(annoncees.into())).flatten();
    // La page est là, et pas l'image qu'elle annonce : ce n'est pas une page sans image (🐞 545).
    let echec = (annoncee && recu.is_none()).then(|| "son image n'est pas venue".to_string());
    Ok(Moisson {
        echec,
        recus: recu.into_iter().collect(),
        page: Some(sources::apercu_de_la_page(adresse, &html)),
        ..Moisson::default()
    })
}

/// **Les variantes d'une image courent ensemble**, et la meilleure qui répond gagne.
///
/// Essayées l'une après l'autre, chaque variante absente — l'original en `.jpg` quand il est en
/// `.png` — coûtait un aller-retour entier avant la suivante. Toutes partent à la fois ; ce que
/// [`Course`] décide à chaque réponse fait le reste. Les perdantes finissent seules, et leur
/// réponse se perd.
fn course<'m>(
    groupe: Vec<String>,
    piste: &Piste,
    mut montrer: Option<&mut (dyn FnMut(Recu) + 'm)>,
) -> Result<(String, Arrivee), (String, String)> {
    let (envoi, recu) = std::sync::mpsc::channel();
    let partir = |rangs: std::ops::Range<usize>| {
        for rang in rangs {
            let (envoi, url, piste) = (envoi.clone(), groupe[rang].clone(), piste.clone());
            std::thread::spawn(move || {
                let _ = envoi.send((rang, rapatrier_l_image(&url, &piste)));
            });
        }
    };
    // **Quand une copie peut se montrer, elle part seule d'abord** : la copie
    // reçue — la dernière variante, la plus légère — mettait 1,9 à 3,6 s à arriver quand
    // l'original de 2 Mo lui disputait la bande passante, contre 0,4 s seule. Les autres
    // partent dès qu'elle a répondu.
    let tout = 0..groupe.len();
    let mut en_attente = match montrer {
        Some(_) if groupe.len() > 1 => {
            partir(groupe.len() - 1..groupe.len());
            Some(0..groupe.len() - 1)
        }
        _ => {
            partir(tout);
            None
        }
    };
    let mut course = Course::nouvelle(groupe.len(), montrer.is_some());
    while let Ok((rang, issue)) = recu.recv() {
        if let Some(reste) = en_attente.take() {
            partir(reste);
        }
        match course.recevoir(rang, issue) {
            Decision::Attendre => {}
            Decision::Montrer(copie) => {
                if let Some(montrer) = montrer.as_deref_mut() {
                    montrer(copie);
                }
            }
            Decision::Gagne(i, arrivee) => return Ok((groupe[i].clone(), arrivee)),
            Decision::Perdu(i, raison) => return Err((groupe[i].clone(), raison)),
        }
    }
    drop(envoi);
    Err((groupe[0].clone(), "aucune reponse".into()))
}

/// **Ce que sait une course, réponse après réponse** — pure, éprouvée sans réseau.
struct Course {
    etats: Vec<Option<Result<Recu, String>>>,
    /// Peut-on montrer une copie en attendant ? Et laquelle l'a été.
    montrer: bool,
    montree: Option<usize>,
}

/// Ce que la course décide après une réponse.
enum Decision {
    /// Un rang meilleur que toute réponse reçue n'a pas encore répondu.
    Attendre,
    /// Une copie est arrivée, des meilleures se font attendre : la montrer.
    Montrer(Recu),
    /// Ce rang a gagné : tous ceux qui le précèdent ont échoué.
    Gagne(usize, Arrivee),
    /// Tous ont échoué ; ce rang a la raison la plus parlante, celle de la copie reçue.
    Perdu(usize, String),
}

impl Course {
    fn nouvelle(rangs: usize, montrer: bool) -> Self {
        Self {
            etats: (0..rangs).map(|_| None).collect(),
            montrer,
            montree: None,
        }
    }

    fn recevoir(&mut self, rang: usize, issue: Result<Recu, String>) -> Decision {
        self.etats[rang] = Some(issue);
        match vainqueur(&self.etats) {
            Issue::Gagne(i) if self.montree == Some(i) => Decision::Gagne(i, Arrivee::DejaMontree),
            Issue::Gagne(i) => {
                let Some(Ok(recu)) = self.etats[i].take() else {
                    unreachable!("le vainqueur a répondu une image")
                };
                let arrivee = if self.montree.is_some() {
                    Arrivee::Meilleure(recu)
                } else {
                    Arrivee::Nouvelle(recu)
                };
                Decision::Gagne(i, arrivee)
            }
            Issue::Attendre if self.montrer && self.montree.is_none() => {
                match self.etats.iter().position(|e| matches!(e, Some(Ok(_)))) {
                    Some(copie) => {
                        self.montree = Some(copie);
                        match &self.etats[copie] {
                            Some(Ok(recu)) => Decision::Montrer(recu.clone()),
                            _ => Decision::Attendre,
                        }
                    }
                    None => Decision::Attendre,
                }
            }
            Issue::Attendre => Decision::Attendre,
            Issue::Perdu => {
                let derniere = self
                    .etats
                    .iter()
                    .rposition(|e| matches!(e, Some(Err(_))))
                    .unwrap_or(0);
                let raison = match self.etats[derniere].take() {
                    Some(Err(e)) => e,
                    _ => "aucune reponse".into(),
                };
                Decision::Perdu(derniere, raison)
            }
        }
    }
}

/// Ce qu'une course sait, au point où elle en est.
#[derive(Debug, PartialEq, Eq)]
enum Issue {
    /// Ce rang a répondu une image, et tous ceux qui le précèdent ont échoué.
    Gagne(usize),
    /// Tous ont échoué.
    Perdu,
    /// Un rang meilleur que toute réponse reçue n'a pas encore répondu.
    Attendre,
}

/// **Qui gagne**, à ce point de la course : le premier rang qui n'a pas échoué décide.
fn vainqueur<T, E>(etats: &[Option<Result<T, E>>]) -> Issue {
    for (rang, etat) in etats.iter().enumerate() {
        match etat {
            None => return Issue::Attendre,
            Some(Ok(_)) => return Issue::Gagne(rang),
            Some(Err(_)) => {}
        }
    }
    Issue::Perdu
}

/// Le site d'une adresse, ce qu'un message peut nommer.
fn hote(url: &str) -> String {
    sources::decouper(url).map(|a| a.hote).unwrap_or_default()
}

/// **Ce qui s'est passé, et sur quel site** : tout ce que l'écran et le journal disent d'une adresse. Son chemin et sa suite
/// peuvent porter un secret, et le journal se partage (🐞 425).
fn du_site(url: &str, raison: &str) -> String {
    match hote(url) {
        site if site.is_empty() => raison.to_string(),
        site => format!("{site} : {raison}"),
    }
}

/// La ligne du journal quand une image arrive.
fn image_venue(url: &str, ms: u128, pages: usize) -> String {
    let dit = format!("image rapatriee en {ms} ms, {pages} page(s) lue(s)");
    format!("[Glucose] depot : {}", du_site(url, &dit))
}

/// Le site du premier de ces candidats.
fn hote_de(file: &[Candidat]) -> String {
    file.first().map_or_else(String::new, |c| match c {
        Candidat::Image(u) | Candidat::Page(u) => hote(u),
    })
}

/// Ce que dit une adresse d'image qui rend autre chose : peut-être une page.
const PAS_UNE_IMAGE: &str = "la reponse n'est pas une image";

/// Les octets de cette adresse, au bout de cette piste.
fn prendre(url: &str, piste: &Piste) -> Result<Vec<u8>, String> {
    super::telecharger_sur(Sortie::ImagesDuWeb, url, OCTETS_MAX, piste).map_err(String::from)
}

/// Télécharge cette adresse, et la rend si ce sont bien les octets d'une image — en mémoire :
/// rien ne passe plus par le dossier temporaire (DEPOT-4).
fn rapatrier_l_image(url: &str, piste: &Piste) -> Result<Recu, String> {
    let octets = prendre(url, piste).inspect_err(|e| dire(url, e))?;
    if !sources::est_une_image(&octets) {
        dire(url, PAS_UNE_IMAGE);
        return Err(PAS_UNE_IMAGE.into());
    }
    Recu::nouveau(&sources::nom_pour(url), octets).ok_or_else(|| "une image vide".into())
}

/// Ce qu'un essai a donné, quand `GLUCOSE_DEPOT` le demande : l'original de Pinterest manque
/// souvent, et savoir lequel a répondu est ce qui dira si l'ordre des candidats est juste.
fn dire(url: &str, raison: &str) {
    if std::env::var_os("GLUCOSE_DEPOT").is_some() {
        crate::dire_erreur!("[Glucose] depot : {url} -- {raison}");
    }
}

#[cfg(test)]
mod tests;
