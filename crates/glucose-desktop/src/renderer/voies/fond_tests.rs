//! **« Texte nu », la grille et la photo** (fiche 676), par les deux entrées du rendu.

use crate::app::GlucoseApp;
use crate::params::{Pointer, SceneOverlay};
use crate::present::banc_gpu;
use crate::renderer::{Confie, Regard};
use glucose_core::hit_priority::PickKind;
use glucose_core::store::Entourage;
use glucose_core::types::{Annotation, BoardImage, Contour, Viewport};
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
    rendre_en_visant(app, &[])
}

/// La même image, pendant qu'une flèche vise ces nœuds.
fn rendre_en_visant(
    app: &mut GlucoseApp,
    designees: &[(String, f32)],
) -> (Pixmap, Confie, Option<Pixmap>) {
    let overlay = SceneOverlay {
        editing: app.editing_session.as_ref(),
        designees,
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

/// Les lueurs confiées à la carte graphique, tuiles du monde comprises : chacune est-elle découpée par sa carte ?
fn decoupees(c: &Confie) -> Vec<bool> {
    let tuiles = c.monde_lueurs.tuiles.iter();
    let du_monde = tuiles.flat_map(|t| t.elements.iter());
    (c.lueurs.iter().chain(du_monde))
        .map(|l| l.carte[2] > l.carte[0])
        .collect()
}

/// **Visé par une flèche, un texte nu luit autour de ses mots, jamais derrière** (fiche 682), sur les deux voies ; et la lueur monte
/// de rien.
#[test]
fn texte_nu_682_vise_il_luit_autour_de_ses_mots() {
    let mut app = un_texte();
    let toile = app.renderer.theme.bg_canvas.to_color_u8();
    // Douze points au-dessus de la carte, entre deux points de la grille.
    let autour = (DESSOUS.0 + 8, 150 - 12);
    let rouge = |p: &Pixmap, (x, y): (u32, u32)| p.pixel(x, y).expect("dans l'écran").red();

    let (repos, confie, _) = rendre(&mut app);
    assert!(decoupees(&confie).is_empty(), "au repos, aucune lueur");
    assert!(rouge(&repos, autour).abs_diff(toile.red()) <= 1);

    // Pendant un geste, il quitte sa tuile et se pose à part : toujours sans lueur.
    let tableau = app.store.project.active_board_id.clone();
    app.store.begin_live_edit();
    app.store.update_annotation(&tableau, "t", |a| {
        if let Annotation::Text { x, .. } = a {
            *x += 1.0;
        }
    });
    let (_, confie, _) = rendre(&mut app);
    assert!(decoupees(&confie).is_empty(), "en plein geste non plus");
    app.store.end_live_edit();

    let vise = [("t".to_string(), 1.0)];
    let (image, confie, par_la_carte) = rendre_en_visant(&mut app, &vise);
    assert_eq!(decoupees(&confie), [true]);
    for image in std::iter::once(&image).chain(&par_la_carte) {
        assert!(rouge(image, autour) > toile.red() + 20, "autour, elle luit");
        assert!(
            rouge(image, DESSOUS).abs_diff(toile.red()) <= 1,
            "derrière, non"
        );
    }

    let a_peine = [("t".to_string(), 0.1)];
    let (image, ..) = rendre_en_visant(&mut app, &a_peine);
    assert!(
        rouge(&image, autour) < toile.red() + 15,
        "elle monte de rien"
    );
}

/// **Un mot seul s'attrape par toute sa boîte** (fiche 682) : sans papier, elle ne se voit plus, et elle se prend toujours, jusqu'à
/// son bord droit, loin des lettres.
#[test]
fn texte_nu_682_un_mot_seul_s_attrape_par_toute_sa_boite() {
    let mut app = un_texte();
    let etroite = glucose_core::resize::MIN_TEXT_CARD_WIDTH;
    let tableau = app.store.project.active_board_id.clone();
    app.store.update_annotation(&tableau, "t", |a| {
        if let Annotation::Text { width, height, .. } = a {
            (*width, *height) = (Some(etroite), Some(1.0));
        }
    });
    rendre(&mut app);
    // Le doigt demande 44 points : il les a, même dans la carte la plus étroite.
    // Au bord, une poignée répondrait à sa place : au milieu et aux trois quarts, c'est bien le texte.
    for y in [2.0, 24.0, 46.0] {
        for x in [2.0, etroite / 2.0, etroite * 0.75, etroite - 2.0] {
            let pris = app.pick_candidates_at(x, y);
            let texte = pris.iter().any(|c| c.id == "t" && c.kind == PickKind::Text);
            assert!(texte, "{x} {y} : {pris:?}");
        }
    }
}

/// **Posé sur une photo, il garde son papier**, au processeur, sur la carte graphique et dans la tuile du monde qui le portait nu.
#[test]
fn texte_nu_676_sur_une_photo_le_papier_revient() {
    let mut app = un_texte();
    let papier = app.renderer.theme.card_paper.to_color_u8();
    let (_, confie, _) = rendre(&mut app);
    assert!(decoupees(&confie).is_empty(), "nu");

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

/// Le texte, vu à ×2, porte-t-il un pixel plein de cette couleur ? Loin de ses bords, où sont les poignées.
fn porte(image: &Pixmap, (r, g, b): (u8, u8, u8)) -> bool {
    let mut points = (160..420).flat_map(|y| (220..780).map(move |x| (x, y)));
    points.any(|(x, y)| {
        let p = image.pixel(x, y).expect("dans l'écran");
        let ecarts = [(p.red(), r), (p.green(), g), (p.blue(), b)];
        ecarts.iter().all(|(a, b)| a.abs_diff(*b) <= 2)
    })
}

/// Récrit le texte et sa couleur, sans changer sa place.
fn recrire(app: &mut GlucoseApp, mots: &str, teinte: Option<&str>) {
    let tableau = app.store.project.active_board_id.clone();
    app.store.update_annotation(&tableau, "t", |a| {
        if let Annotation::Text { text, color, .. } = a {
            *text = mots.into();
            *color = teinte.map(str::to_string);
        }
    });
}

/// Le rose du nuancier, éclairci jusqu'à 7 pour 1 dans la membrane la plus claire : calculé à part, jamais relu de la loi.
const ROSE: (u8, u8, u8) = (255, 143, 199);

/// **La couleur choisie est l'encre d'un texte nu** (fiche 683), au processeur, sur la carte graphique et dans un export : ses mots la
/// portent, même le temps d'écrire. Du code garde la sienne ; un texte sans couleur, et un texte sur son papier, aussi.
#[test]
fn texte_nu_683_la_couleur_choisie_est_son_encre() {
    let mut app = un_texte();
    let tableau = app.store.project.active_board_id.clone();
    // Vu à ×2 : le fût d'une lettre y couvre des pixels entiers.
    let vue = Viewport {
        scale: 2.0,
        x: 200.0,
        y: 150.0,
    };
    app.store.set_viewport(&tableau, vue);
    let c = app.renderer.theme.card_body.to_color_u8();
    let corps = (c.red(), c.green(), c.blue());
    let voir = |app: &mut GlucoseApp, attendu: (bool, bool), quoi: &str| {
        let (image, _, par_la_carte) = rendre(app);
        for image in std::iter::once(&image).chain(&par_la_carte) {
            assert_eq!((porte(image, ROSE), porte(image, corps)), attendu, "{quoi}");
        }
    };
    let rose = Some("#f472b6");
    recrire(&mut app, "mil mil", rose);
    voir(&mut app, (true, false), "ses mots");
    let svg = |app: &GlucoseApp| {
        app.rendre_le_svg(crate::persist::export::svg::Photos::Originaux)
            .expect("un SVG")
    };
    assert!(!svg(&app).contains("#ff8fc7"), "le réglage reste ici");
    app.store.clear_selection();
    app.store.selected_annotation_ids.push("t".into());
    (app.store).entourer_la_selection(Entourage::Contour(Contour::Nu));
    assert!(
        svg(&app).contains("#ff8fc7"),
        "nu dans le document, l'export aussi"
    );
    (app.store).entourer_la_selection(Entourage::Libre);
    app.store.clear_selection();

    app.start_text_edit("t".into(), "mil mil".into());
    voir(&mut app, (true, false), "le temps d'écrire");
    app.editing_session = None;

    recrire(&mut app, "`mil mil`", rose);
    voir(&mut app, (false, true), "du code");
    recrire(&mut app, "mil mil", None);
    voir(&mut app, (false, true), "sans couleur choisie");
    recrire(&mut app, "mil mil", rose);
    app.renderer.theme.texte_nu = false;
    voir(&mut app, (false, true), "sur son papier");
    assert!(!svg(&app).contains("#ff8fc7"));
}

/// **De loin aussi** : les lignes grises d'un texte nu sont grises de son encre (GRIS-1), dans la tuile du monde comme au processeur.
#[test]
fn texte_nu_683_de_loin_ses_lignes_ont_son_encre() {
    let mut app = un_texte();
    let tableau = app.store.project.active_board_id.clone();
    let vue = Viewport {
        scale: 0.15,
        x: 200.0,
        y: 150.0,
    };
    app.store.set_viewport(&tableau, vue);
    // De combien le rouge dépasse le vert, là où il le dépasse le plus sous le texte.
    let rose = |image: &Pixmap| {
        let points = (150..180).flat_map(|y| (200..250).map(move |x| (x, y)));
        let ecart = points.map(|(x, y)| {
            let p = image.pixel(x, y).expect("dans l'écran");
            i32::from(p.red()) - i32::from(p.green())
        });
        ecart.max().unwrap_or(0)
    };
    let mots = "mil mil mil mil mil mil mil";
    for (couleur, attendu) in [(Some("#f472b6"), true), (None, false)] {
        recrire(&mut app, mots, couleur);
        let (image, _, par_la_carte) = rendre(&mut app);
        for image in std::iter::once(&image).chain(&par_la_carte) {
            assert_eq!(rose(image) > 5, attendu, "{couleur:?}");
        }
    }
}
