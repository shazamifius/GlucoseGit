//! **PLACE-1** (fiche 185 § 4) : le cadre d'une membrane qu'une IA redimensionne ou déplace.

use super::{appeler, board};
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::types::BoardImage;

fn vide() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app
}

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = board(app);
    app.store.boite_d_un_noeud(&b, id).expect("le nœud")
}

/// Une membrane « m » en (0, 0), et un texte « t » posé dedans.
fn une_membrane_et_son_texte() -> GlucoseApp {
    let mut app = vide();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","titre":"M","x":0,"y":0,"largeur":800,"hauteur":600}"#,
    );
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"t","texte":"Dedans.","dans":"m","x":400,"y":300}"#,
    );
    app
}

/// **Rétrécie par une IA, elle garde son contenu** : jamais plus serrée que lui plus l'écart.
#[test]
fn place_1_une_membrane_retrecie_garde_son_contenu() {
    let mut app = une_membrane_et_son_texte();
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","largeur":100,"hauteur":100}"#,
    );
    let (m, t) = (boite(&app, "m"), boite(&app, "t"));
    assert!(m.contains_rect(t), "{m:?} ne contient plus {t:?}");
    assert!(
        m.right() >= t.right() + 30.0 && m.bottom() >= t.bottom() + 30.0,
        "{m:?}"
    );
    let dit = appeler(&mut app, "glucose_verifier", "{}");
    assert_eq!(
        dit.get("propre"),
        Some(&Json::Bool(true)),
        "{}",
        dit.ecrire()
    );
}

/// **Déplacée par une IA, son contenu la suit** : le cadre ne part pas seul.
#[test]
fn place_1_une_membrane_deplacee_emporte_son_contenu() {
    let mut app = une_membrane_et_son_texte();
    let t = boite(&app, "t");
    appeler(
        &mut app,
        "glucose_poser_membrane",
        r#"{"id":"m","x":2000,"y":0}"#,
    );
    let (m, t2) = (boite(&app, "m"), boite(&app, "t"));
    assert_eq!((m.left, t2.left - t.left), (2000.0, 2000.0));
    assert!(m.contains_rect(t2), "{m:?} {t2:?}");
}

/// **Agrandie sur un voisin, elle l'écarte** (fiche 596) ; sur une photo verrouillée, qui ne s'écarte pas, l'IA est avertie.
#[test]
fn place_1_une_membrane_agrandie_ecarte_son_voisin_ou_le_dit() {
    let mut app = une_membrane_et_son_texte();
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"v","texte":"Voisin.","x":1000,"y":100}"#,
    );
    let agrandir = |app: &mut GlucoseApp, largeur: u32| {
        let a = format!(r#"{{"id":"m","largeur":{largeur},"hauteur":600}}"#);
        appeler(app, "glucose_poser_membrane", &a)
    };
    let dit = agrandir(&mut app, 1500);
    assert!(dit.get("attention").is_none(), "{}", dit.ecrire());
    let (m, v) = (boite(&app, "m"), boite(&app, "v"));
    assert_eq!(m.width, 1500.0);
    assert!(!m.overlaps(v), "{m:?} {v:?}");
    let b = board(&app);
    let mut mur = BoardImage::new("p", 6000.0, 300.0, 200.0, 200.0);
    mur.locked = true;
    app.store.add_image(&b, mur);
    let dit = agrandir(&mut app, 7000);
    assert!(dit.get("attention").is_some(), "{}", dit.ecrire());
}

/// **Un texte qu'une IA allonge pousse comme sous la main de l'humain** (fiche 185 § 7,
/// POUSSER-145) : le 27/11, le plan du relais allongé a fait grandir sa bulle sur une note de
/// l'humain. Sa membrane grandit, et le voisin de dessous descend : rien ne se chevauche.
#[test]
fn place_1_un_texte_allonge_pousse_le_voisin_de_sa_membrane() {
    let mut app = une_membrane_et_son_texte();
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"v","texte":"Voisin.","x":400,"y":700}"#,
    );
    let avant = boite(&app, "v");
    let long = format!(
        r#"{{"id":"t","texte":"{}"}}"#,
        "Une ligne.\\n\\n".repeat(20)
    );
    appeler(&mut app, "glucose_ecrire", &long);
    let (m, v) = (boite(&app, "m"), boite(&app, "v"));
    assert!(
        m.bottom() > avant.top,
        "la membrane a grandi jusqu'au voisin : {m:?}"
    );
    assert!(
        v.top >= m.bottom(),
        "le voisin est poussé sous elle : {v:?} {m:?}"
    );
    assert_eq!(v.left, avant.left, "il descend, sans glisser de côté");
    let dit = appeler(&mut app, "glucose_verifier", "{}");
    assert_eq!(
        dit.get("propre"),
        Some(&Json::Bool(true)),
        "{}",
        dit.ecrire()
    );
}
