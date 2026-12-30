//! **« Texte nu »** (fiche 670) : sans papier, la lueur passe sous les lettres, au processeur, sur la carte graphique et dans les
//! tuiles du monde ; le texte qu'on écrit garde le sien.

use super::tests::rendus_de_l_application;
use crate::app::GlucoseApp;
use glucose_core::types::{Annotation, Viewport};
use tiny_skia::Pixmap;

/// Une application, un texte de 240 × 60 à (200, 150) de l'écran, d'une couleur choisie : sa lueur est pleine.
fn un_texte() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let tableau = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
    }
    let vue = Viewport {
        scale: 1.0,
        x: 200.0,
        y: 150.0,
    };
    app.store.set_viewport(&tableau, vue);
    let mut carte = Annotation::text("t", 0.0, 0.0, "mot");
    if let Annotation::Text {
        width,
        height,
        color,
        ..
    } = &mut carte
    {
        (*width, *height) = (Some(240.0), Some(60.0));
        *color = Some("#f472b6".into());
    }
    app.store.add_annotation(&tableau, carte);
    app.ui.current_toast = None;
    app
}

/// La couleur au bout droit de la carte, loin de ses lettres.
fn sous_le_texte(image: &Pixmap) -> (u8, u8, u8) {
    let p = image.pixel(200 + 200, 150 + 30).expect("dans l'écran");
    (p.red(), p.green(), p.blue())
}

/// Chaque lueur confiée à la carte graphique est-elle découpée par sa carte ?
fn decoupees(lueurs: &[crate::present::lueurs_gpu::Lueur]) -> Vec<bool> {
    lueurs.iter().map(|l| l.carte[2] > l.carte[0]).collect()
}

#[test]
fn texte_nu_670_la_lueur_passe_sous_les_lettres() {
    let mut app = un_texte();
    let papier = app.renderer.theme.card_paper.to_color_u8();
    let papier = (papier.red(), papier.green(), papier.blue());

    let (image, lueurs) = rendus_de_l_application(&mut app);
    assert_eq!(sous_le_texte(&image), papier, "avec son papier");
    assert_eq!(decoupees(&lueurs), [true]);

    app.renderer.theme.texte_nu = true;
    let (image, lueurs) = rendus_de_l_application(&mut app);
    let (r, v, _) = sous_le_texte(&image);
    assert!(
        r > papier.0 + 20 && r > v + 10,
        "nu, sa lueur rose : {r} {v}"
    );
    assert_eq!(decoupees(&lueurs), [false], "la tuile s'est relevée");

    app.start_text_edit("t".into(), "mot".into());
    let (image, lueurs) = rendus_de_l_application(&mut app);
    assert_eq!(sous_le_texte(&image), papier, "le temps d'écrire");
    assert_eq!(decoupees(&lueurs), [true]);
}
