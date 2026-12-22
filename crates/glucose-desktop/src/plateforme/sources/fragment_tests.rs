//! Ce que la balise d'une image glissée dit de ses adresses (fiche 462).

use super::super::{candidats_du_depot, Candidat};
use super::image_du_fragment;

/// La plus grande taille d'abord, `src` à la fin ; un titre qui porte un `>`, une adresse qui porte une virgule, un
/// `data-src` d'avant ne trompent pas la lecture.
#[test]
fn glisser_462_la_plus_grande_taille_d_abord() {
    let html = r#"<meta http-equiv="content-type" content="text/html; charset=utf-8"><a href="https://ex.org/p"><img
        alt="a > b" data-src="https://ex.org/attente.gif" src="https://ex.org/i?w=600&amp;q=1"
        srcset="https://ex.org/i,c?w=640 640w, //ex.org/i?w=2400&amp;q=1 2400w,https://ex.org/nue"></a>"#;
    assert_eq!(
        image_du_fragment(html),
        [
            "https://ex.org/i?w=2400&q=1",
            "https://ex.org/i,c?w=640",
            "https://ex.org/nue",
            "https://ex.org/i?w=600&q=1",
        ]
    );
}

/// Un texte choisi dans un article, deux images, ou aucune : ce n'est pas une image qu'on dépose.
#[test]
fn glisser_462_un_texte_choisi_n_est_pas_une_image() {
    let image = r#"<img src="https://ex.org/i.png">"#;
    assert_eq!(image_du_fragment(image), ["https://ex.org/i.png"]);
    assert_eq!(image_du_fragment(&format!("{image}\0")).len(), 1);
    for html in [
        format!("<p>un mot {image}</p>"),
        format!("{image}<p>un mot</p>"),
        format!("{image} et la suite"),
        format!("{image}{image}"),
        "<b></b>".to_string(),
        "<img src=\"/relative.png\">".to_string(),
        "<img src=\"https://ex.org/i.png".to_string(),
    ] {
        assert!(image_du_fragment(&html).is_empty(), "{html}");
    }
}

/// Le lien d'abord s'il désigne une image, puis la balise — des images même sans extension —, les pages à la fin.
#[test]
fn glisser_462_l_image_passe_avant_la_page() {
    let images = ["https://cdn.ex/photo?w=2400".to_string()];
    let ordre = |lien: &str| candidats_du_depot(&images, &[lien.to_string()]);
    let image = Candidat::Image(images[0].clone());
    assert_eq!(
        ordre("https://ex.org/photos/1"),
        [
            image.clone(),
            Candidat::Page("https://ex.org/photos/1".into())
        ]
    );
    assert_eq!(
        ordre("https://ex.org/grande.jpg"),
        [Candidat::Image("https://ex.org/grande.jpg".into()), image]
    );
}
