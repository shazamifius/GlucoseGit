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
