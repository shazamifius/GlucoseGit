//! Ce que la balise d'une image glissée dit de ses adresses (fiche 462).

use super::super::{candidats_du_depot, Candidat};
use super::{fragment_de_windows, image_du_fragment};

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

/// **Une image sans lien** (fiche 466) : le navigateur donne pour lien sa propre adresse, la petite. La grande passe devant.
#[test]
fn glisser_466_la_petite_donnee_pour_lien_ne_passe_pas_devant() {
    for (petite, grande) in [
        ("https://ex.org/petite.png", "https://ex.org/grande.png"),
        ("https://ex.org/i?w=600", "https://ex.org/i?w=2400"),
    ] {
        let images = image_du_fragment(&format!(
            r#"<img src="{petite}" srcset="{petite} 400w, {grande} 1600w">"#
        ));
        assert_eq!(
            candidats_du_depot(&images, &[petite.to_string()]),
            [grande, petite].map(|u| Candidat::Image(u.into()))
        );
    }
}

/// Ce que Chromium écrit sous Windows (`clipboard_util_win.cc`) : dix chiffres, des rangs en octets — un accent en
/// compte deux.
fn sous_windows(fragment: &str) -> Vec<u8> {
    let en_tete = |a: usize, b: usize, c: usize, d: usize| {
        format!(
            "Version:0.9\r\nStartHTML:{a:010}\r\nEndHTML:{b:010}\r\nStartFragment:{c:010}\r\n\
             EndFragment:{d:010}\r\nSourceURL:https://ex.org/été\r\n"
        )
    };
    let (avant, apres) = (
        "<html>\r\n<body>\r\n<!--StartFragment-->",
        "<!--EndFragment-->\r\n</body>\r\n</html>",
    );
    let debut = en_tete(0, 0, 0, 0).len();
    let (c, d) = (debut + avant.len(), debut + avant.len() + fragment.len());
    [
        &en_tete(debut, d + apres.len(), c, d),
        avant,
        fragment,
        apres,
    ]
    .concat()
    .into_bytes()
}

#[test]
fn glisser_464_le_fragment_de_windows() {
    let image =
        r#"<img alt="été" src="https://ex.org/i?w=600" srcset="https://ex.org/i?w=2400 2400w">"#;
    let lu = fragment_de_windows(&sous_windows(image));
    assert_eq!(lu, image);
    assert_eq!(image_du_fragment(&lu)[0], "https://ex.org/i?w=2400");
    // Un zéro à la fin, des lignes de Firefox (un seul saut), des zéros de moins : le même fragment.
    let mut autre = String::from_utf8(sous_windows(image)).expect("de l'UTF-8");
    autre.push('\0');
    assert_eq!(fragment_de_windows(autre.as_bytes()), image);
}

/// Un en-tête qui ment, coupé ou absent ne rend rien, et ne tombe pas.
#[test]
fn glisser_464_un_en_tete_qui_ment() {
    let vrai = sous_windows("<img src='https://ex.org/i.png'>");
    for coupe in 0..vrai.len() {
        fragment_de_windows(&vrai[..coupe]);
    }
    for menteur in [
        "StartFragment:90\r\nEndFragment:10\r\n<img>",
        "StartFragment:-1\r\nEndFragment:-1\r\n<img>",
        "StartFragment:0\r\nEndFragment:99999999999999999999999\r\n<img>",
        "StartFragment:0\r\nEndFragment:4000\r\n<img>",
        "<img src='https://ex.org/StartFragment:0'>",
        // Des rangs écrits dans la page, sans en-tête.
        "<pre>\r\nStartFragment:0\r\nEndFragment:5\r\n</pre>",
        "",
    ] {
        assert_eq!(fragment_de_windows(menteur.as_bytes()), "", "{menteur}");
    }
}
