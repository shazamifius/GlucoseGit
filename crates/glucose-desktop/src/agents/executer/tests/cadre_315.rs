//! **La porte suit la loi du cadre de la main** (🐞 92, fiche 315) : un nœud posé « dans » une
//! membrane contre son bord gauche ou haut glisse à la marge, sans l'élargir de ce côté.

use super::{appeler, board};
use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::membrane_space::MARGE_DE_MEMBRANE;

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = board(app);
    app.store.project.annotation(&b, id).expect(id).bounds()
}

#[test]
fn cadre_315_la_porte_glisse_dans_la_marge_sans_elargir_a_gauche() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"bulle","titre":"Cadre","x":0,"y":0,"largeur":600,"hauteur":400}"#,
    );
    let avant = boite(&app, "bulle");
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"t","texte":"contre le bord","dans":"bulle","x":4,"y":6}"#,
    );
    let t = boite(&app, "t");
    assert_eq!(
        (t.left, t.top),
        (
            avant.left + MARGE_DE_MEMBRANE,
            avant.top + MARGE_DE_MEMBRANE
        ),
        "glissé à la marge"
    );
    let apres = boite(&app, "bulle");
    assert_eq!(
        (apres.left, apres.top),
        (avant.left, avant.top),
        "ni à gauche ni en haut"
    );
}

/// **🐞 93 — par la porte, le titre d'une membrane rangée dans une autre tient dans la marge** :
/// un grand titre (sa membrane est grande) posé contre le haut de sa mère glisse jusqu'à ce que le
/// haut de son titre soit à la marge, et la mère ne grandit pas vers le haut.
#[test]
fn cadre_93_la_porte_garde_la_marge_jusqu_au_haut_du_titre() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"mere","titre":"Mère","x":0,"y":0,"largeur":4000,"hauteur":3000}"#,
    );
    let avant = boite(&app, "mere");
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"fille","titre":"Un grand titre","dans":"mere","x":4,"y":6,"largeur":1600,"hauteur":1200}"#,
    );
    let b = board(&app);
    let fille = app.store.project.annotation(&b, "fille").expect("fille");
    let haut = glucose_core::membrane_titre::elevation(1600.0, 1200.0);
    assert!(haut > MARGE_DE_MEMBRANE, "un titre plus haut que la marge");
    assert_eq!(
        fille.encre().top,
        avant.top + MARGE_DE_MEMBRANE,
        "le haut du titre"
    );
    assert_eq!(fille.bounds().top, avant.top + MARGE_DE_MEMBRANE + haut);
    assert_eq!(
        boite(&app, "mere").top,
        avant.top,
        "la mère ne grandit pas en haut"
    );
}

/// La boîte vue d'un nœud : son encre (sa boîte, et le titre d'une membrane).
fn vue(app: &GlucoseApp, id: &str) -> Rect {
    let b = board(app);
    app.store.project.annotation(&b, id).expect(id).encre()
}

/// **🐞 94 — « sous le contenu », l'écart se mesure jusqu'au haut du titre** : une membrane au grand
/// titre posée sans position sous un texte frère garde l'écart entre le bas du texte et le haut de
/// son titre, pas seulement de son trait.
#[test]
fn cadre_94_sous_le_contenu_l_ecart_va_jusqu_au_titre() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"mere","titre":"Mère","x":0,"y":-30000,"largeur":12000,"hauteur":9000}"#,
    );
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"t","texte":"Court","dans":"mere","x":200,"y":-28000,"largeur":100}"#,
    );
    // Un titre (450) plus haut que le texte n'est large : partie du trait, la place libre irait à
    // droite du texte, plus près qu'en dessous.
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"fille","titre":"Un grand titre","dans":"mere","largeur":8000,"hauteur":6000}"#,
    );
    let (t, fille) = (boite(&app, "t"), vue(&app, "fille"));
    assert!(
        fille.height - boite(&app, "fille").height > 400.0,
        "un grand titre"
    );
    assert_eq!(fille.left, t.left, "sous le texte, pas à côté : {fille:?}");
    assert!(
        (fille.top - (t.bottom() + 30.0)).abs() < 1e-6,
        "le haut du titre à l'écart du texte : texte {t:?}, fille vue {fille:?}"
    );
}

/// **🐞 94 — le titre d'une membrane est un obstacle** : un texte demandé dans la bande du grand
/// titre d'une membrane voisine n'y reste pas.
#[test]
fn cadre_94_le_titre_d_une_voisine_gene_la_place() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"voisine","titre":"Un grand titre","x":0,"y":1000,"largeur":1600,"hauteur":1200}"#,
    );
    let titre = glucose_core::membrane_titre::bande(boite(&app, "voisine"));
    assert!(titre.height > 60.0, "un grand titre : {titre:?}");
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"t","texte":"Pas sur le titre","x":40,"y":950,"largeur":200}"#,
    );
    let t = boite(&app, "t");
    assert!(
        !t.overlaps(titre),
        "le texte {t:?} ne couvre pas le titre {titre:?}"
    );
}

/// **🐞 94 (b) — un cadre jamais plus serré que son contenu, titres compris** : le cadre tenu d'une
/// mère dont une fille titrée touche le haut garde la marge au-dessus du titre de la fille.
#[test]
fn cadre_94_le_cadre_tenu_garde_la_marge_au_dessus_des_titres() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"mere","titre":"Mère","x":0,"y":0,"largeur":4000,"hauteur":3000}"#,
    );
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"fille","titre":"Un grand titre","dans":"mere","largeur":1600,"hauteur":1200}"#,
    );
    let (b, fille) = (board(&app), vue(&app, "fille"));
    let serre = Rect::new(0.0, fille.top + 500.0, 4000.0, 3000.0);
    let tenu = app.store.cadre_tenu(&b, "mere", serre).expect("un cadre");
    assert_eq!(tenu.top, fille.top - MARGE_DE_MEMBRANE, "{tenu:?}");
}

/// **🐞 94 — « à droite de tout », le haut est celui de ce qu'on voit** : sous un grand titre, un
/// nœud posé sans position s'aligne sur le haut du titre, pas sur le trait.
#[test]
fn cadre_94_a_droite_de_tout_le_haut_est_celui_du_titre() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","titre":"Un grand titre","x":0,"y":-5000,"largeur":1600,"hauteur":1200}"#,
    );
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"t","texte":"À droite"}"#,
    );
    assert_eq!(boite(&app, "t").top, vue(&app, "m").top);
}

/// **🐞 94 — déplacer une membrane titrée sous un texte** : son titre ne se pose pas sur lui.
#[test]
fn cadre_94_deplacer_garde_le_titre_hors_du_voisin() {
    let mut app = GlucoseApp::new();
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"t","texte":"Au-dessus","x":0,"y":-8000,"largeur":200}"#,
    );
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","titre":"Un grand titre","x":3000,"y":-8000,"largeur":1600,"hauteur":1200}"#,
    );
    appeler(
        &mut app,
        "glucose_deplacer",
        r#"{"id":"m","x":0,"y":-7930}"#,
    );
    let (t, m) = (boite(&app, "t"), vue(&app, "m"));
    assert!(
        !m.overlaps(t),
        "le titre {m:?} ne couvre pas le texte {t:?}"
    );
}
