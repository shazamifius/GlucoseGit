//! **COPIER-1 — la sélection, prête à partir sous toutes ses formes** (fiche 59).
//!
//! La demande, le 09/10 : « copier l'image » et « copier » étaient deux gestes, et ne devraient
//! en être qu'un ; un `Ctrl+V` dans Discord doit envoyer l'image, plusieurs images les envoyer
//! toutes — et partout, pas seulement dans Discord ; dans Glucose, rien ne change : un bloc
//! recolle un bloc. Et le glisser de même : « une image reste une image ».
//!
//! `Ctrl+C` emporte donc tout ce qu'une autre application peut vouloir : le **lot** de Glucose,
//! le **texte** des nœuds de texte, et les **images** elles-mêmes — l'image seule en PNG et en
//! pixels, chaque image en fichier, telle qu'on la voit. Ce module les rassemble, et dit **lesquelles
//! partent** ([`Formes::offertes`]) ; ce que chaque système en fait, et quand il les fabrique, vit
//! dans `plateforme` (`selection_windows`, `selection_x11`).
//!
//! Les images se lisent **une fois**, et servent au lot, qui les garde entières, comme aux fichiers.
//!
//! **Un script se glisse comme son fichier** (CODE-1) : lâché dans Maya ou dans un dossier, c'est
//! `joints.py`, tel qu'il est écrit ici. Au presse-papiers, il reste du texte : coller un script, c'est coller ses lignes.

use super::menu_image::{extension_de, preparer};
use super::{Fichier, Formes};
use crate::persist::objets::Objets;
use crate::persist::photo_cadree::telle_qu_on_la_voit;
use glucose_core::file_kind;
use glucose_core::persist::histoire::{contenu_nom, contenu_origine, nature};
use glucose_core::store::journal::Origine;
use glucose_core::types::{Annotation, AssetStore, BoardImage, NomsDesPhotos, Project};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// **Rassemble les formes d'un lot.** L'image seule ne se prépare que si on la demande — le
/// presse-papiers la veut, le glisser non. Lourd (une lecture par image, parfois un décodage) :
/// jamais sur le fil qui dessine, sauf pour le glisser, bloquant de toute façon.
///
/// Le lot porte **ce qui voyage** de chaque image (`cles_qui_voyagent`) : sa photo, ou l'affiche
/// d'une vidéo gardée à côté — dont le fichier reste à côté, nommé par son chemin (fiche 198 § 5).
/// Les autres applications reçoivent, elles, le fichier même.
pub fn rassembler(
    lot: &Project,
    objets: &Objets,
    origines: &[Origine],
    (texte, avec_l_image_seule): (Option<String>, bool),
) -> Formes {
    let mut actifs = AssetStore::new();
    let mut fichiers = Vec::new();
    let mut lus: HashMap<&str, Option<Arc<Vec<u8>>>> = HashMap::new();
    let mut lire = |cle| {
        (lus.entry(cle))
            .or_insert_with(|| objets.lire_en_attendant(cle).map(Arc::new))
            .clone()
    };
    let mut vues = HashSet::new();
    let mut absentes = Vec::new();
    let noms = objets.noms();
    for img in lot.toutes_les_images() {
        for cle in img.cles_qui_voyagent() {
            if actifs.get(cle).is_none() {
                match lire(cle) {
                    Some(octets) => actifs.insert(cle, octets.as_ref().clone()),
                    None => absentes.push(cle.to_string()),
                }
            }
        }
        let Some(cle) = img.src.as_deref() else {
            continue;
        };
        // La même photo sous deux cadres est deux images.
        let (g, h, d, b) = img.crop.marges();
        if !vues.insert((cle, [g, h, d, b].map(f64::to_bits))) {
            continue;
        }
        let Some(octets) = lire(cle).and_then(|o| cadree(img, o)) else {
            continue;
        };
        fichiers.push(Fichier {
            nom: nom_en_fichier(&noms, cle, &octets),
            octets,
        });
    }
    if !avec_l_image_seule {
        fichiers.extend(scripts(lot));
    }
    // Ce que le lot dit de plus que ses nœuds : il reste sur cet appareil, comme le presse-papiers.
    let noms_dits = (actifs.blobs.keys())
        .filter_map(|cle| Some((nature::NOM, contenu_nom(cle, noms.retenu(cle)?))));
    let origines_dites = (origines.iter()).map(|o| (nature::ORIGINE, contenu_origine(o)));
    let image = match (avec_l_image_seule, fichiers.as_slice()) {
        (true, [seul]) => preparer(&seul.octets).ok(),
        _ => None,
    };
    Formes {
        absentes,
        lot: glucose_core::persist::encode_avec((lot, &actifs, 0), noms_dits.chain(origines_dites)),
        texte,
        image,
        fichiers,
        date: lot.created_at,
    }
}

/// Cette image telle qu'on la voit ; ses octets mêmes, sans copie, si rien ne la recadre.
fn cadree(img: &BoardImage, octets: Arc<Vec<u8>>) -> Option<Arc<Vec<u8>>> {
    match img.crop.est_entier() {
        true => Some(octets),
        false => telle_qu_on_la_voit(img, octets.to_vec()).map(|(o, _)| Arc::new(o)),
    }
}

/// Les scripts du lot, tels qu'ils sortent.
fn sortis(lot: &Project) -> impl Iterator<Item = file_kind::Sorti<'_>> {
    let annotations = lot.boards.iter().flat_map(|b| b.annotations.iter());
    annotations.filter_map(|a| {
        let Annotation::Text { text, .. } = a else {
            return None;
        };
        file_kind::sortir(text)
    })
}

/// Les mêmes, chacun en fichier.
fn scripts(lot: &Project) -> impl Iterator<Item = Fichier> + '_ {
    sortis(lot).map(|s| Fichier {
        octets: Arc::new(s.octets.into_owned()),
        nom: s.nom,
    })
}

/// **Ce qu'un départ change à un script** : un signe ajouté ici, que son encodage n'a pas, le fait partir en UTF-8.
pub(super) fn ce_qui_change(lot: &Project) -> Option<String> {
    let s = sortis(lot).find(|s| s.quitte.is_some())?;
    Some(format!(
        "« {} » part en UTF-8 : un signe ajouté n'existe pas en {}",
        s.nom, s.quitte?
    ))
}

/// **Le nom d'une image en fichier** : celui du fichier d'où elle vient quand on le connaît, sinon
/// « image » ; et l'extension que la signature de ses octets dit — un PNG nommé `.jpg` serait
/// refusé par plus d'une application.
fn nom_en_fichier(noms: &NomsDesPhotos, cle: &str, octets: &[u8]) -> String {
    let base = crate::persist::objets::nom_du_fichier(noms, cle)
        .and_then(|nom| Path::new(nom).file_stem()?.to_str())
        .unwrap_or("image");
    format!("{base}.{}", extension_de(octets).0)
}

#[cfg(test)]
mod tests;
