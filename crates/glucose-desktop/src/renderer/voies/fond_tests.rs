//! **« Texte nu », la grille et la photo** (fiche 676), par les deux entrées du rendu.

use crate::app::GlucoseApp;
use crate::params::{Pointer, SceneOverlay};
use crate::present::banc_gpu;
use crate::renderer::{Confie, Regard};
use glucose_core::types::{Annotation, BoardImage, Viewport};
use tiny_skia::Pixmap;

const TAILLE: (u32, u32) = (1200, 800);
/// Un point de la grille sous le texte, loin de ses lettres, et un autre hors de lui : en (240, 60) et (480, 60) du monde.
const DESSOUS: (u32, u32) = (200 + 240, 150 + 60);
const DEHORS: (u32, u32) = (200 + 480, 150 + 60);

/// Un texte de 300 × 140 à (200, 150) de l'écran, d'une couleur choisie : sa lueur est pleine. « Texte nu » est allumé.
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
        (*width, *height) = (Some(300.0), Some(140.0));
        *color = Some("#f472b6".into());
    }
    app.store.add_annotation(&tableau, carte);
    app.ui.current_toast = None;
    app.renderer.theme.texte_nu = true;
    app
}

/// L'image du processeur, ce que l'autre voie confie, et l'image que la carte graphique en compose s'il y en a une.
fn rendre(app: &mut GlucoseApp) -> (Pixmap, Confie, Option<Pixmap>) {
    let overlay = SceneOverlay {
        editing: app.editing_session.as_ref(),
        ..SceneOverlay::sans_rien(&app.active_guides)
    };
    let (ici, regard) = (Pointer { x: 0.0, y: 0.0 }, Regard::immobile());
    let neuf = || Pixmap::new(TAILLE.0, TAILLE.1).expect("pixmap");
    let (mut image, mut dessous, mut dessus) = (neuf(), neuf(), neuf());
    let (r, ui) = (&mut app.renderer, &mut app.ui);
    r.render(&mut image.as_mut(), &app.store, ui, overlay, ici, regard);
    let confie = r.rendre_les_couches(
        &mut dessous.as_mut(),
        &mut dessus.as_mut(),
        &app.store,
        (ui, ici),
        overlay,
        regard,
    );
    let par_la_carte = banc_gpu::carte().and_then(|(peripherique, file)| {
        banc_gpu::composer_les_cinq_temps(
            (&peripherique, &file),
            TAILLE,
            &confie,
            (&dessous, &dessus),
            &|cle| confie.pixels(r, cle),
        )
    });
    (image, confie, par_la_carte)
}

/// De combien ce point tranche sur ce qui l'entoure, en niveaux.
fn relief(image: &Pixmap, (x, y): (u32, u32)) -> i32 {
    let lire = |x, y| i32::from(image.pixel(x, y).expect("dans l'écran").green());
    lire(x, y) - (lire(x - 8, y) + lire(x + 8, y)) / 2
}

fn efface(confie: &Confie, (x, y): (u32, u32)) -> bool {
    confie.points_effaces.efface((f64::from(x), f64::from(y)))
}

/// **Pas de points entre les mots** : sous la boîte d'un texte nu, les deux voies les effacent ; à côté, ils restent. Le texte qu'on
/// écrit a son papier, qui les couvre.
#[test]
fn texte_nu_676_les_points_s_effacent_sous_le_texte() {
    let mut app = un_texte();
    let (image, confie, par_la_carte) = rendre(&mut app);
    for image in std::iter::once(&image).chain(&par_la_carte) {
        assert!(relief(image, DEHORS) > 8, "à côté, le point reste");
        assert!(relief(image, DESSOUS).abs() <= 2, "sous le texte, aucun");
    }
    assert!(efface(&confie, DESSOUS) && !efface(&confie, DEHORS));

    app.start_text_edit("t".into(), "mot".into());
    let (_, confie, _) = rendre(&mut app);
    assert!(!efface(&confie, DESSOUS), "son papier le couvre déjà");

    app.editing_session = None;
    app.renderer.theme.texte_nu = false;
    let (_, confie, _) = rendre(&mut app);
    assert_eq!(confie.points_effaces.pour_la_carte().0, 0, "éteint, rien");
}

/// **Posé sur une photo, il garde son papier**, au processeur, sur la carte graphique et dans la tuile du monde qui le portait nu.
#[test]
fn texte_nu_676_sur_une_photo_le_papier_revient() {
    let mut app = un_texte();
    let papier = app.renderer.theme.card_paper.to_color_u8();
    let decoupees = |c: &Confie| -> Vec<bool> {
        let tuiles = c.monde_lueurs.tuiles.iter();
        let du_monde = tuiles.flat_map(|t| t.elements.iter());
        (c.lueurs.iter().chain(du_monde))
            .map(|l| l.carte[2] > l.carte[0])
            .collect()
    };
    let (_, confie, _) = rendre(&mut app);
    assert_eq!(decoupees(&confie), [false], "nu");

    let tableau = app.store.project.active_board_id.clone();
    let photo = BoardImage::new("p", 240.0, 110.0, 100.0, 40.0);
    app.store.add_image(&tableau, photo);
    let (image, confie, _) = rendre(&mut app);
    let p = image.pixel(DESSOUS.0, DESSOUS.1).expect("dans l'écran");
    assert_eq!(
        (p.red(), p.green(), p.blue()),
        (papier.red(), papier.green(), papier.blue())
    );
    assert_eq!(decoupees(&confie), [true], "la tuile s'est relevée");
    assert!(!efface(&confie, DESSOUS));
}
