//! **Un tableau de Pinterest, rapatrié d'un coup** : son flux, puis l'image de chaque épingle, en une seule livraison.

use super::{chercher_parmi, dire, prendre, Arrivee, Moisson, Piste, Recu};
use crate::plateforme::politique::Sortie;
use crate::plateforme::reconnaitre;
use crate::plateforme::sources::{self, Epingle, Epingles};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

/// Combien d'images se cherchent à la fois. Chacune essaie déjà ses variantes ensemble : tout demander d'un coup ferait
/// plus de cent requêtes au même serveur, qui répondrait « trop de demandes ».
const A_LA_FOIS: usize = 4;

/// **Les épingles du tableau que l'une de ces adresses désigne**, ou rien : aucune n'est un tableau, il est secret ou
/// vide, ou aucune image n'est venue. L'appelant fait alors comme pour n'importe quelle adresse.
pub(super) fn epingles_de<'a>(adresses: impl IntoIterator<Item = &'a str>) -> Option<Moisson> {
    let piste = Piste::neuve();
    let flux = (adresses.into_iter())
        .find_map(|a| sources::flux_des_epingles(a).or_else(|| flux_du_raccourci(a, &piste)))?;
    let octets = prendre(&flux, &piste)
        .inspect_err(|e| dire(&flux, e))
        .ok()?;
    let lues = sources::epingles_du_flux(&String::from_utf8_lossy(&octets))?;
    rassembler(lues, |epingle| {
        let candidats = sources::candidats(std::slice::from_ref(&epingle.image));
        match chercher_parmi(candidats.into(), &piste, None) {
            Ok(Arrivee::Nouvelle(recu) | Arrivee::Meilleure(recu)) => Some(recu),
            _ => None,
        }
    })
}

/// Le flux du tableau où mène cette adresse courte ; rien si elle n'en est pas une, ou mène à une épingle seule.
fn flux_du_raccourci(url: &str, piste: &Piste) -> Option<String> {
    if !sources::est_un_raccourci_d_epingles(url) {
        return None;
    }
    let sortie = Sortie::ImagesDuWeb;
    reconnaitre(sortie, url, piste, sources::au_bout_du_raccourci)
}

/// **Une moisson de toutes les images que `chercher` ramène**, dans l'ordre du tableau, à part du réseau pour qu'une
/// épreuve la tienne. Celles qui manquent se comptent.
fn rassembler(
    lues: Epingles,
    chercher: impl Fn(&Epingle) -> Option<Recu> + Sync,
) -> Option<Moisson> {
    let Epingles { titre, epingles } = lues;
    let suivante = AtomicUsize::new(0);
    let venues: Vec<Mutex<Option<Recu>>> = epingles.iter().map(|_| Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..A_LA_FOIS.min(epingles.len()) {
            s.spawn(|| {
                while let Some((rang, epingle)) = {
                    let rang = suivante.fetch_add(1, Ordering::Relaxed);
                    epingles.get(rang).map(|e| (rang, e))
                } {
                    let recu = chercher(epingle).map(|r| r.venu_de(epingle.page.clone()));
                    if let Ok(mut place) = venues[rang].lock() {
                        *place = recu;
                    }
                }
            });
        }
    });
    let recus: Vec<Recu> = (venues.into_iter())
        .filter_map(|v| v.into_inner().ok().flatten())
        .collect();
    let n = recus.len();
    (n > 0).then(|| Moisson {
        illisibles: epingles.len() - n,
        recus,
        remarque: Some("les plus récentes : Pinterest n'en donne pas plus".into()),
        ensemble: Some(titre.unwrap_or_else(|| "Pinterest".into())),
        ..Moisson::default()
    })
}

/// **Toutes ces photos**, celles d'une page (fiche 523), dans son ordre. Ce qui n'est qu'un pictogramme s'écarte sans se
/// compter ; ce qui ne vient pas se compte.
pub fn photos_de(photos: &[String]) -> Result<Moisson, String> {
    let piste = Piste::neuve();
    assembler(photos, |url| {
        match chercher_parmi(sources::en_images(url.to_string()).into(), &piste, None) {
            Ok(Arrivee::Nouvelle(recu) | Arrivee::Meilleure(recu)) => Some(recu),
            _ => None,
        }
    })
}

/// [`photos_de`], à part du réseau.
fn assembler(
    photos: &[String],
    chercher: impl Fn(&str) -> Option<Recu> + Sync,
) -> Result<Moisson, String> {
    let epingles = (photos.iter())
        .map(|p| Epingle {
            image: p.clone(),
            page: None,
        })
        .collect();
    let lues = Epingles {
        titre: None,
        epingles,
    };
    let venues = rassembler(lues, |e| chercher(&e.image)).ok_or("aucune photo n'est venue")?;
    let taille = |r: &Recu| {
        let lecteur = image::ImageReader::new(std::io::Cursor::new(&r.octets));
        lecteur.with_guessed_format().ok()?.into_dimensions().ok()
    };
    let recus = (venues.recus.into_iter())
        .filter(|r| taille(r).is_some_and(sources::assez_grande))
        .collect();
    Ok(Moisson {
        recus,
        illisibles: venues.illisibles,
        ..Moisson::default()
    })
}

#[cfg(test)]
#[path = "ensemble_tests.rs"]
mod tests;
