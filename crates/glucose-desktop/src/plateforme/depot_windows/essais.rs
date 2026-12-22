//! **Quoi essayer pour une image glissée d'un navigateur sous Windows** (fiches 53 et 464) : les formats se lisent dans
//! [`super::formats`], la décision est celle de Wayland ([`sources::candidats_du_depot`]).

use super::super::moisson::{self, Moisson};
use super::super::sources::{self, candidats_du_depot, decouper, Candidat};
use super::{adresses, formats, Sorte};
use crate::dimensions::dimensions_des_octets;
use windows::Win32::System::Com::IDataObject;

/// **Ce qu'il faut essayer pour avoir l'image, ou une plus grande que celle livrée** (fiche 464). Des fichiers, un
/// lot, un document téléchargé se posent tels quels.
pub(super) fn a_essayer(
    objet: &IDataObject,
    sorte: &Sorte,
    recolte: &mut Moisson,
) -> Vec<Candidat> {
    let livree = match recolte.recus.as_slice() {
        [une] => dimensions_des_octets(&une.octets).is_some(),
        _ => false,
    };
    if matches!(sorte, Sorte::Contenu) && !livree {
        return Vec::new();
    }
    let images = formats::images_de_la_page(objet);
    let adresses = if images.is_empty() && matches!(sorte, Sorte::Repli) {
        adresses_a_rapatrier(objet, recolte)
    } else {
        adresses(objet)
    };
    let mut essais = candidats_du_depot(&images, &adresses);
    recolte.origine = adresses.iter().find(|a| decouper(a).is_some()).cloned();
    match sorte {
        // L'image est là : une page n'en annoncerait qu'une autre, la sienne.
        Sorte::Contenu => essais.retain(|c| matches!(c, Candidat::Image(_))),
        Sorte::Repli => dire_le_repli(&adresses, recolte),
    }
    essais
}

/// **Toutes les adresses que ce dépôt porte** : celles des formats de texte et de page, et
/// celles des raccourcis qu'on s'apprêtait à poser en liens.
fn adresses_a_rapatrier(objet: &IDataObject, repli: &Moisson) -> Vec<String> {
    let mut adresses = formats::adresses_portees(objet);
    adresses.extend(moisson::lire_les_raccourcis(&repli.chemins).1);
    adresses.extend(moisson::separer_les_raccourcis(repli.recus.clone()).1);
    adresses.extend(repli.liens.iter().cloned());
    adresses
}

/// **Ce qu'un dépôt replié portait, en une ligne**, toujours (fiche 53 § 7) : combien
/// d'adresses, combien d'images de Pinterest parmi elles, et si le navigateur a glissé une
/// vignette. C'est ce qui dira s'il faut attendre la page de l'épingle, ou si l'image peut
/// paraître tout de suite.
fn dire_le_repli(adresses: &[String], repli: &Moisson) {
    let pinterest = adresses
        .iter()
        .filter(|a| sources::variantes_pinterest(a).is_some())
        .count();
    let vignette = repli.recus.iter().any(|r| !r.est_un_raccourci());
    crate::dire!(
        "[Glucose] depot : {} adresse(s), dont {pinterest} image(s) de Pinterest ; vignette glissee : {}",
        adresses.len(),
        if vignette { "oui" } else { "non" }
    );
}
