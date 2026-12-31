//! **« Texte nu »** (fiche 670) : sans papier, aucune lueur derrière les mots (fiche 682), au processeur, sur la carte graphique,
//! dans les tuiles du monde et dans un export ; le texte qu'on écrit garde les siens.

use super::tests::rendus_de_l_application;
use crate::app::GlucoseApp;
use glucose_core::store::Entourage;
use glucose_core::types::{Annotation, Contour, Viewport};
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
fn texte_nu_670_ni_papier_ni_lueur_sous_les_lettres() {
    let mut app = un_texte();
    let papier = app.renderer.theme.card_paper.to_color_u8();
    let papier = (papier.red(), papier.green(), papier.blue());
    let toile = app.renderer.theme.bg_canvas.to_color_u8();
    let toile = (toile.red(), toile.green(), toile.blue());

    let (image, lueurs) = rendus_de_l_application(&mut app);
    assert_eq!(sous_le_texte(&image), papier, "avec son papier");
    assert_eq!(decoupees(&lueurs), [true]);

    app.renderer.theme.texte_nu = true;
    let (image, lueurs) = rendus_de_l_application(&mut app);
    assert_eq!(sous_le_texte(&image), toile, "nu, il ne reste que la toile");
    assert!(lueurs.is_empty(), "la tuile s'est relevée, sans lueur");

    app.start_text_edit("t".into(), "mot".into());
    let (image, lueurs) = rendus_de_l_application(&mut app);
    assert_eq!(sous_le_texte(&image), papier, "le temps d'écrire");
    assert_eq!(decoupees(&lueurs), [true]);
}

/// **Un export vectoriel montre ce que le canevas montre** (fiche 682) : nu, il n'écrit aucune lueur.
#[test]
fn texte_nu_682_l_export_n_a_pas_de_lueur() {
    let mut app = un_texte();
    let flous = |app: &GlucoseApp| {
        let svg = app.rendre_le_svg(crate::persist::export::svg::Photos::Originaux);
        svg.expect("un SVG").matches("<filter ").count()
    };
    assert_eq!(flous(&app), 1, "avec son papier");
    app.renderer.theme.texte_nu = true;
    assert_eq!(
        flous(&app),
        1,
        "un réglage de cet appareil ne sort pas (fiche 726)"
    );
    app.store.clear_selection();
    app.store.selected_annotation_ids.push("t".into());
    (app.store).entourer_la_selection(Entourage::Contour(Contour::Nu));
    assert_eq!(flous(&app), 0, "nu dans le document");
}
