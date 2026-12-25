//! **L'ordre d'un rangement** : les images triées avant d'être posées (fiche 225).
//!
//! Par la taille ou le rapport, une mesure ; par le nom ou l'ordre d'ajout, ce que l'image dit
//! d'elle-même — le « Arrange by name » et le « by addition » de PureRef. Le tri est stable :
//! deux images égales pour lui gardent l'ordre où elles se tenaient.
//!
//! **L'ordre d'ajout n'a pas de date à lire** : il est déjà écrit dans l'identifiant. Glucose
//! numérote chaque nœud qu'il crée, et le compteur domine tout numéro déjà présent (ID-1) ; un
//! numéro plus grand est un nœud venu après. Une copie est une image nouvelle — elle vient
//! après, comme chez PureRef. Un identifiant sans numéro (posé par un agent qui l'a choisi)
//! ne dit pas quand il est venu : il va à la fin, dans l'ordre où il se tenait.

use super::{ratio, OrganizeSort};
use crate::miroir_disque::comparer_les_noms;
use crate::store::numeric_suffix;
use crate::types::{BoardImage, NomsDesPhotos};
use std::cmp::Ordering;

/// Les images dans l'ordre demandé ; `OrganizeSort::None` laisse l'ordre tel quel.
pub(super) fn trier(
    images: &[BoardImage],
    sort: OrganizeSort,
    noms: &NomsDesPhotos,
) -> Vec<BoardImage> {
    let mut triees = images.to_vec();
    match sort {
        OrganizeSort::None => {}
        OrganizeSort::NameAsc => triees.sort_by(|a, b| par_nom(a, b, noms)),
        OrganizeSort::Ajout => triees.sort_by(par_ajout),
        OrganizeSort::Chemin => triees.sort_by(|a, b| par_chemin(a, b, noms)),
        OrganizeSort::Hasard(graine) => melanger(&mut triees, graine),
        _ => triees.sort_by(|a, b| par_mesure(a, b, sort)),
    }
    triees
}

/// Par le nom, comme un explorateur ; une image sans nom après, dans l'ordre d'ajout.
fn par_nom(a: &BoardImage, b: &BoardImage, noms: &NomsDesPhotos) -> Ordering {
    match (noms.de(a), noms.de(b)) {
        (Some(x), Some(y)) => comparer_les_noms(x, y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => par_ajout(a, b),
    }
}

/// Par le chemin entier, comme un explorateur ; une image sans fichier après, dans l'ordre d'ajout.
/// La clé d'un fichier posé ne nomme pas son dossier (fiche 474) : les photos d'un même dossier
/// restent ensemble, rangées par leur nom. Celles d'un document d'avant, dont la clé est le chemin,
/// se rangent comme hier, devant : mêlées aux autres, les deux ordres se contrediraient.
fn par_chemin(a: &BoardImage, b: &BoardImage, noms: &NomsDesPhotos) -> Ordering {
    match (chemin(a, noms), chemin(b, noms)) {
        (Some(x), Some(y)) => match (a.dossier_d_origine(), b.dossier_d_origine()) {
            (Some(d), Some(e)) => d.cmp(e).then_with(|| par_nom(a, b, noms)),
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (None, None) => comparer_les_noms(x, y),
        },
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => par_ajout(a, b),
    }
}

/// Le chemin de son fichier, si elle vient d'un fichier ([`NomsDesPhotos::de`]).
fn chemin<'a>(i: &'a BoardImage, noms: &NomsDesPhotos) -> Option<&'a str> {
    noms.de(i).and(i.src.as_deref())
}

/// **Fisher-Yates**, tiré par le hasard de Glucose ([`crate::hasard`]) : chaque ordre aussi
/// probable qu'un autre.
fn melanger(images: &mut [BoardImage], graine: u64) {
    let mut hasard = crate::hasard::Hasard::de(graine);
    for i in (1..images.len()).rev() {
        let j = (hasard.suivant() % (i as u64 + 1)) as usize;
        images.swap(i, j);
    }
}

/// La plus ancienne d'abord ; un identifiant sans numéro, à la fin.
fn par_ajout(a: &BoardImage, b: &BoardImage) -> Ordering {
    match (numeric_suffix(&a.id), numeric_suffix(&b.id)) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// Par la surface ou le rapport, dans le sens que le tri dit.
fn par_mesure(a: &BoardImage, b: &BoardImage, sort: OrganizeSort) -> Ordering {
    let cle: fn(&BoardImage) -> f64 = match sort {
        OrganizeSort::SizeDesc | OrganizeSort::SizeAsc => |i| i.width * i.height,
        _ => ratio,
    };
    let ordre = cle(a).total_cmp(&cle(b));
    if matches!(sort, OrganizeSort::SizeDesc | OrganizeSort::RatioLandscape) {
        ordre.reverse()
    } else {
        ordre
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(id: &str, src: Option<&str>) -> BoardImage {
        let mut img = BoardImage::new(id, 0.0, 0.0, 10.0, 10.0);
        img.src = src.map(str::to_string);
        img
    }

    fn ids(images: &[BoardImage]) -> Vec<&str> {
        images.iter().map(|i| i.id.as_str()).collect()
    }

    #[test]
    fn par_nom_comme_un_explorateur_et_les_collees_a_la_fin() {
        let images = [
            image("img-9", Some("collee:123")),
            image("img-5", Some("/photos/photo 10.png")),
            image("img-4", Some("C:\\Images\\Été.jpg")),
            image("img-8", Some("/photos/photo 2.png")),
            image("img-3", None),
            image("img-7", Some("/photos/zèbre.jpg")),
        ];
        let triees = trier(&images, OrganizeSort::NameAsc, &NomsDesPhotos::default());
        assert_eq!(
            ids(&triees),
            ["img-4", "img-8", "img-5", "img-7", "img-3", "img-9"],
            "« Été » sans son accent, « photo 2 » avant « photo 10 » ; sans nom, par ajout"
        );
    }

    #[test]
    fn par_ajout_le_numero_de_l_identifiant_et_les_sans_numero_a_la_fin() {
        let images = [
            image("img-paste-n3rk-120", None),
            image("photo-choisie", None),
            image("img-9", None),
            image("img-n3rk-30", None),
            image("autre-choisie", None),
        ];
        let triees = trier(&images, OrganizeSort::Ajout, &NomsDesPhotos::default());
        assert_eq!(
            ids(&triees),
            [
                "img-9",
                "img-n3rk-30",
                "img-paste-n3rk-120",
                "photo-choisie",
                "autre-choisie"
            ],
            "9 < 30 < 120 (et non l'ordre des lettres) ; sans numéro, l'ordre d'avant"
        );
    }

    #[test]
    fn par_chemin_un_dossier_apres_l_autre() {
        let images = [
            image("img-1", Some("/b/a.png")),
            image("img-9", Some("collee:9")),
            image("img-3", Some("/a/z.png")),
            image("img-4", Some("/a/b.png")),
            image("img-2", Some("collee:1")),
        ];
        let triees = trier(&images, OrganizeSort::Chemin, &NomsDesPhotos::default());
        assert_eq!(
            ids(&triees),
            ["img-4", "img-3", "img-1", "img-2", "img-9"],
            "le nom seul dirait a, b, z ; sans fichier, par ajout"
        );
    }

    #[test]
    fn par_chemin_un_dossier_qui_ne_dit_pas_son_nom() {
        let images = [
            image("img-1", Some("fichier:b7/11/a.png")),
            image("img-2", Some("fichier:a3/99/photo 10.png")),
            image("img-3", Some("fichier:b7/00/z.png")),
            image("img-4", Some("fichier:a3/ff/photo 2.png")),
        ];
        let triees = trier(&images, OrganizeSort::Chemin, &NomsDesPhotos::default());
        assert_eq!(
            ids(&triees),
            ["img-4", "img-2", "img-1", "img-3"],
            "chaque dossier ensemble, par le nom dedans"
        );
    }

    #[test]
    fn par_chemin_un_document_d_avant_se_range_comme_hier() {
        let images = [
            image("img-1", Some("fichier:b7/11/a.png")),
            image("img-2", Some("https://un.site/a.png")),
            image("img-3", Some("fichier:a3/99/b.png")),
            image("img-4", Some("/photos/10/a.png")),
            image("img-5", Some("C:\\Images\\a.png")),
            image("img-6", Some("fichier:sans\\a.png")),
            image("img-7", Some("/photos/2/z.png")),
            image("img-8", Some("collee:9")),
        ];
        let hier = |a: &&BoardImage, b: &&BoardImage| {
            comparer_les_noms(a.src.as_deref().unwrap(), b.src.as_deref().unwrap())
        };
        let mut avant: Vec<_> = images
            .iter()
            .filter(|i| chemin(i, &NomsDesPhotos::default()).is_some())
            .collect();
        avant.retain(|i| i.dossier_d_origine().is_none());
        avant.sort_by(hier);
        let mut attendu: Vec<_> = avant.iter().map(|i| i.id.as_str()).collect();
        attendu.extend(["img-3", "img-1", "img-8"]);
        for tour in 0..images.len() {
            let mut images = images.clone();
            images.rotate_left(tour);
            assert_eq!(
                ids(&trier(
                    &images,
                    OrganizeSort::Chemin,
                    &NomsDesPhotos::default()
                )),
                attendu,
                "les chemins d'avant comme hier, puis dossier par dossier, puis les collées"
            );
        }
        assert!(
            attendu.iter().position(|i| *i == "img-7") < attendu.iter().position(|i| *i == "img-4"),
            "le dossier 2 avant le dossier 10"
        );
    }

    #[test]
    fn au_hasard_la_graine_decide_et_rien_ne_se_perd() {
        let images: Vec<_> = (0..20).map(|k| image(&format!("img-{k}"), None)).collect();
        let une = trier(&images, OrganizeSort::Hasard(7), &NomsDesPhotos::default());
        assert_eq!(
            ids(&une),
            ids(&trier(
                &images,
                OrganizeSort::Hasard(7),
                &NomsDesPhotos::default()
            )),
            "la même graine"
        );
        assert_ne!(
            ids(&une),
            ids(&trier(
                &images,
                OrganizeSort::Hasard(8),
                &NomsDesPhotos::default()
            )),
            "une autre graine"
        );
        assert_ne!(ids(&une), ids(&images), "mélangé");
        let mut toutes = ids(&une);
        toutes.sort_unstable();
        let mut avant = ids(&images);
        avant.sort_unstable();
        assert_eq!(toutes, avant, "chacune une fois");
    }

    #[test]
    fn le_nom_d_une_image() {
        let noms = NomsDesPhotos::default();
        assert_eq!(
            noms.de(&image("a", Some("/x/y/chat.png"))),
            Some("chat.png")
        );
        assert_eq!(noms.de(&image("a", Some("D:\\chat.png"))), Some("chat.png"));
        assert_eq!(noms.de(&image("a", Some("collee:42"))), None);
        assert_eq!(noms.de(&image("a", Some("/x/"))), None);
        assert_eq!(noms.de(&image("a", None)), None);
    }

    /// **Une photo neuve se range sous son vrai nom**, que sa clé ne dit pas : par le nom comme par le chemin.
    #[test]
    fn nom_329_une_photo_se_range_sous_le_nom_retenu() {
        let images = [
            image("1", Some("fichier:d/1/image.png")),
            image("2", Some("fichier:d/2/image.png")),
        ];
        let mut noms = NomsDesPhotos::default();
        noms.retenir("fichier:d/1/image.png", "zebre.png");
        noms.retenir("fichier:d/2/image.png", "abeille.png");
        for sort in [OrganizeSort::NameAsc, OrganizeSort::Chemin] {
            let ids: Vec<String> = (trier(&images, sort, &noms).into_iter())
                .map(|i| i.id)
                .collect();
            assert_eq!(ids, ["2", "1"], "{sort:?}");
        }
    }
}
