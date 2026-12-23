//! L'adresse d'un tableau, et ce que son flux donne — la forme d'un vrai flux de Pinterest, raccourcie.

use super::*;

const FLUX: &str = r#"<?xml version="1.0" encoding="utf-8"?><rss version="2.0"><channel>
<title>Salon &amp; cuisine</title><link>https://www.pinterest.com/ana/salon</link>
<item><title>Une lampe</title><link>https://www.pinterest.com/pin/11/</link>
<description>&lt;a href=&quot;https://www.pinterest.com/pin/11/&quot;&gt;&lt;img src=&quot;https://i.pinimg.com/236x/aa/bb/cc/un.jpg&quot;&gt;&lt;/a&gt;Une lampe</description></item>
<item><title>Sans image</title><link>https://www.pinterest.com/pin/12/</link><description>rien</description></item>
<item><title>Un fauteuil</title><link>javascript:alert(1)</link>
<description>&lt;img src=&quot;https://i.pinimg.com/236x/aa/bb/cc/deux.png&quot;&gt;</description></item>
</channel></rss>"#;

#[test]
fn epingles_l_adresse_d_un_tableau_mene_a_son_flux() {
    let flux = Some("https://www.pinterest.com/ana/salon.rss".to_string());
    for adresse in [
        "https://www.pinterest.com/ana/salon/",
        "https://fr.pinterest.com/ana/salon",
        "https://www.pinterest.fr/ana/salon/?invite_code=x",
        "https://pinterest.co.uk/ana/salon#haut",
        "https://www.pinterest.com/ana/salon.rss",
    ] {
        assert_eq!(flux_des_epingles(adresse), flux, "{adresse}");
    }
}

#[test]
fn epingles_ce_qui_n_est_pas_un_tableau_n_a_pas_de_flux() {
    for adresse in [
        "https://www.pinterest.com/pin/123/",
        "https://www.pinterest.com/ana/",
        "https://www.pinterest.com/ana/_saved/",
        "https://www.pinterest.com/ana/salon/lampes/",
        "https://exemple.fr/ana/salon/",
        "https://pinterest.exemple.fr/ana/salon/",
        "https://monpinterest.com/ana/salon/",
        "https://i.pinimg.com/236x/un.jpg",
    ] {
        assert_eq!(flux_des_epingles(adresse), None, "{adresse}");
    }
}

#[test]
fn epingles_un_flux_rend_ses_images_dans_l_ordre_chacune_avec_sa_page() {
    let lu = epingles_du_flux(FLUX).expect("des épingles");
    assert_eq!(lu.titre.as_deref(), Some("Salon & cuisine"));
    let epingle = |image: &str, page: Option<&str>| Epingle {
        image: format!("https://i.pinimg.com/236x/aa/bb/cc/{image}"),
        page: page.map(String::from),
    };
    // Une page qui n'est pas une adresse du web ne se garde pas : la photo s'ouvrirait dessus.
    assert_eq!(
        lu.epingles,
        [
            epingle("un.jpg", Some("https://www.pinterest.com/pin/11/")),
            epingle("deux.png", None)
        ]
    );
}

#[test]
fn epingles_une_page_ordinaire_n_en_porte_aucune() {
    assert_eq!(
        epingles_du_flux("<html><title>Connexion</title></html>"),
        None
    );
    assert_eq!(epingles_du_flux(""), None);
}
