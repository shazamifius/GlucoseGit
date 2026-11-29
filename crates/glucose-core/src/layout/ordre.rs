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
use crate::types::BoardImage;
use std::cmp::Ordering;

/// Les images dans l'ordre demandé ; `OrganizeSort::None` laisse l'ordre tel quel.
pub(super) fn trier(images: &[BoardImage], sort: OrganizeSort) -> Vec<BoardImage> {
    let mut triees = images.to_vec();
    match sort {
        OrganizeSort::None => {}
        OrganizeSort::NameAsc => triees.sort_by(par_nom),
        OrganizeSort::Ajout => triees.sort_by(par_ajout),
        _ => triees.sort_by(|a, b| par_mesure(a, b, sort)),
    }
    triees
}

/// Par le nom, comme un explorateur ; une image sans nom après, dans l'ordre d'ajout.
fn par_nom(a: &BoardImage, b: &BoardImage) -> Ordering {
    match (a.nom(), b.nom()) {
        (Some(x), Some(y)) => comparer_les_noms(x, y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => par_ajout(a, b),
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
        let triees = trier(&images, OrganizeSort::NameAsc);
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
        let triees = trier(&images, OrganizeSort::Ajout);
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
    fn le_nom_d_une_image() {
        assert_eq!(image("a", Some("/x/y/chat.png")).nom(), Some("chat.png"));
        assert_eq!(image("a", Some("D:\\chat.png")).nom(), Some("chat.png"));
        assert_eq!(image("a", Some("collee:42")).nom(), None);
        assert_eq!(image("a", Some("/x/")).nom(), None);
        assert_eq!(image("a", None).nom(), None);
    }
}
