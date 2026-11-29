use super::*;

const ADRESSE: &str = "https://exemple.fr/article";

#[test]
fn page_202_l_apercu_lit_open_graph_avant_le_reste() {
    let html = r#"<html><head><title>Le titre du document</title>
        <meta name="description" content="Pour les moteurs">
        <meta property="og:title:alt" content="Pas lui">
        <meta property="og:title" content="Le titre de l&#39;aperçu &amp; rien d&apos;autre">
        <meta name="twitter:title" content="Celui de Twitter">
        <meta property="og:description" content="  Ce que la page
            dit d'elle-même  ">
        </head></html>"#;
    let a = apercu_de_la_page(ADRESSE, html);
    assert_eq!(a.adresse, ADRESSE);
    assert_eq!(
        a.titre.as_deref(),
        Some("Le titre de l'aperçu & rien d'autre")
    );
    assert_eq!(
        a.description.as_deref(),
        Some("Ce que la page dit d'elle-même")
    );
}

#[test]
fn page_202_sans_open_graph_le_titre_du_document_et_la_description_des_moteurs() {
    let html = r#"<HTML><HEAD><TITLE>
        Un   titre
        </TITLE><META NAME="description" content="Celle-ci"></HEAD>"#;
    let a = apercu_de_la_page(ADRESSE, html);
    assert_eq!(a.titre.as_deref(), Some("Un titre"));
    assert_eq!(a.description.as_deref(), Some("Celle-ci"));
}

#[test]
fn page_202_une_page_muette_n_a_que_son_adresse() {
    let a = apercu_de_la_page(
        ADRESSE,
        "<p>rien</p><meta property=\"og:title\" content=\"  \">",
    );
    assert_eq!(a.titre, None);
    assert_eq!(a.description, None);
}

#[test]
fn page_202_une_longue_description_se_coupe_au_mot() {
    let longue = "mot ".repeat(200);
    let html = format!("<meta property=\"og:description\" content=\"{longue}\">");
    let d = apercu_de_la_page(ADRESSE, &html).description.unwrap();
    assert!(d.ends_with("mot…"), "{d}");
    assert!(d.chars().count() <= DESCRIPTION_MAX + 1);
}

#[test]
fn page_202_une_esperluette_seule_reste() {
    assert_eq!(
        propre("A & B &inconnu; &#x2014; fin"),
        "A & B &inconnu; — fin"
    );
}
