//! **Un texte libre qu'une IA récrit s'élargit comme sous la main de l'humain** (fiche 198 § 3) :
//! sa largeur suit sa plus longue ligne jusqu'à 600, et il écarte son voisin de droite.

use super::{appeler, board};
use crate::app::GlucoseApp;
use crate::renderer::card::libre::LARGEUR_LIBRE;
use glucose_core::geometry::Rect;
use glucose_core::types::DEFAULT_TEXT_CARD_WIDTH;

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = board(app);
    app.store.boite_d_un_noeud(&b, id).expect("le nœud")
}

/// Un texte libre « t » posé par l'outil Texte en (0, 0), et le voisin « v » qu'une IA pose à sa
/// droite, à sa hauteur.
fn un_texte_libre_et_son_voisin() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    let b = board(&app);
    let (typo, math) = (&app.renderer.typography, &app.renderer.math);
    let carte = crate::interactions::tools::text_card(typo, math, "t", 0.0, 0.0, "Court");
    app.store.add_annotation(&b, carte);
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"v","texte":"Voisin.","x":300,"y":0}"#,
    );
    app
}

#[test]
fn libre_198_une_ia_qui_recrit_un_texte_libre_l_elargit() {
    let mut app = un_texte_libre_et_son_voisin();
    let (court, avant) = (boite(&app, "t"), boite(&app, "v"));
    assert!(court.width < DEFAULT_TEXT_CARD_WIDTH, "un mot : {court:?}");
    let ligne = "Une ligne assez longue pour dépasser la largeur d'avant";
    appeler(
        &mut app,
        "glucose_ecrire",
        &format!(r#"{{"id":"t","texte":"{ligne}"}}"#),
    );
    let (t, v) = (boite(&app, "t"), boite(&app, "v"));
    assert!(
        t.width > DEFAULT_TEXT_CARD_WIDTH && t.width <= f64::from(LARGEUR_LIBRE),
        "il suit sa ligne : {t:?}"
    );
    assert!(t.right() > avant.left, "il atteint son voisin : {t:?}");
    assert!(
        v.left >= t.right() && v.top == avant.top,
        "le voisin s'écarte : {v:?}"
    );
    appeler(&mut app, "glucose_ecrire", r#"{"id":"t","texte":"Court"}"#);
    assert_eq!(boite(&app, "t"), court, "raccourci, il se resserre");
}

/// Le voisin, posé par une IA, n'est pas libre : récrit, il garde sa largeur.
#[test]
fn libre_198_un_texte_d_une_ia_garde_sa_largeur() {
    let mut app = un_texte_libre_et_son_voisin();
    let avant = boite(&app, "v");
    let long = "Un voisin qui s'allonge bien au-delà de sa largeur d'origine, sans s'élargir";
    appeler(
        &mut app,
        "glucose_ecrire",
        &format!(r#"{{"id":"v","texte":"{long}"}}"#),
    );
    assert_eq!(boite(&app, "v").width, avant.width);
}
