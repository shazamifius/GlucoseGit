//! EXPORT-PNG-1 — l'export en image, de bout en bout : ce qu'il porte, ce qu'il tait, et des
//! bandes qui se recousent sans couture.

use super::*;
use crate::epreuve::{attendre_l_export, Dossier};
use glucose_core::types::BoardImage;
use std::time::{Duration, Instant};

/// Une application sans rien dessus.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app
}

/// Une photo unie de 100 × 100, écrite dans le dossier, posée à sa taille, centrée en `x`.
fn poser(app: &mut GlucoseApp, dossier: &Dossier, id: &str, rvb: [u8; 3], x: f64) {
    let fichier = dossier.join(format!("{id}.png"));
    let [r, v, b] = rvb;
    image::RgbaImage::from_pixel(100, 100, image::Rgba([r, v, b, 255]))
        .save(&fichier)
        .expect("une photo d'épreuve");
    let board = app.store.project.active_board_id.clone();
    let mut img = BoardImage::new(id, x, 0.0, 100.0, 100.0);
    img.original_width = 100.0;
    img.original_height = 100.0;
    app.disque
        .objets
        .poser_un_fichier(&fichier.to_string_lossy());
    img.src = Some(fichier.to_string_lossy().into_owned());
    app.store.add_image(&board, img);
    app.store.clear_selection();
}

/// Rouge, vert et bleu sur une rangée, cinquante unités entre chacune.
fn trois_photos(dossier: &Dossier) -> GlucoseApp {
    let mut app = app();
    poser(&mut app, dossier, "rouge", [220, 30, 30], 0.0);
    poser(&mut app, dossier, "vert", [30, 200, 60], 150.0);
    poser(&mut app, dossier, "bleu", [40, 60, 230], 300.0);
    app
}

/// L'image écrite, relue.
fn relire(chemin: &Path) -> image::RgbImage {
    image::open(chemin).expect("une image lisible").to_rgb8()
}

/// Le pixel de l'image où tombe ce point du monde.
fn pixel(image: &image::RgbImage, scene: &Scene, (x, y): (f64, f64)) -> [u8; 3] {
    let px = (scene.vue.x + x * scene.vue.scale) as u32;
    let py = (scene.vue.y + y * scene.vue.scale) as u32;
    image.get_pixel(px, py).0
}

/// La couleur du canevas : celle de tout ce qui n'est pas du contenu.
fn fond(app: &GlucoseApp) -> [u8; 3] {
    let c = app.renderer.theme.bg_canvas.to_color_u8();
    [c.red(), c.green(), c.blue()]
}

/// **La sélection seule, dans sa disposition** : le rouge et le bleu choisis, le vert entre eux
/// ne l'est pas — l'image porte le rouge et le bleu à leur place, et le fond où était le vert.
/// Ni grille de points, ni cadre de sélection : le fond est uni partout où il n'y a rien.
#[test]
fn test_export_png_1_la_selection_seule_dans_sa_disposition() {
    let dossier = Dossier::nouveau("export-png-selection");
    let mut app = trois_photos(&dossier);
    // Une carte de texte et un dossier entre les photos, non choisis : ils n'y sont pas non plus.
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.push(glucose_core::types::Annotation::text(
            "t",
            190.0,
            -20.0,
            "Hors du choix",
        ));
        let mut d = glucose_core::types::CanvasFolder::new("d", "Hors du choix", "b-d");
        (d.x, d.y, d.width, d.height) = (95.0, -10.0, 20.0, 20.0);
        b.folders.push(d);
        // Une zone de gabarit entre le vert et le bleu (fiche 68).
        b.zones.push(glucose_core::types::BoardZone::new(
            "z", 205.0, -45.0, 40.0, 90.0,
        ));
    }
    // Une case de storyboard entre le rouge et le vert : ni elle, ni la zone n'y sont.
    let board = app.store.project.active_board_id.clone();
    let etroite = glucose_core::store::storyboard::Grille {
        largeur: 40.0,
        colonnes: 1,
        ..Default::default()
    };
    app.store
        .poser_le_storyboard(&board, etroite, (55.0, -40.0));
    app.store.selected_image_ids = (vec!["rouge".into(), "bleu".into()]).into();
    let scene = preparer(&app).expect("une sélection");
    assert_eq!((scene.largeur, scene.hauteur), (400, 100), "bord à bord");
    let chemin = dossier.join("selection.png");
    app.exporter_en_image(chemin.clone());
    attendre_l_export(&mut app);

    let image = relire(&chemin);
    assert_eq!(
        (image.width(), image.height()),
        (scene.largeur, scene.hauteur)
    );
    assert_eq!(pixel(&image, &scene, (0.0, 0.0)), [220, 30, 30], "le rouge");
    assert_eq!(
        pixel(&image, &scene, (300.0, 0.0)),
        [40, 60, 230],
        "le bleu"
    );
    assert_eq!(
        pixel(&image, &scene, (150.0, 0.0)),
        fond(&app),
        "le vert n'y est pas"
    );
    assert_eq!(
        pixel(&image, &scene, (105.0, 0.0)),
        fond(&app),
        "le dossier non plus"
    );
    assert_eq!(
        pixel(&image, &scene, (200.0, -10.0)),
        fond(&app),
        "la carte non plus"
    );
    // Entre deux photos, sur toute la hauteur d'une photo : rien que le fond.
    for y in -45..45 {
        for x in [60.0, 75.0, 90.0, 210.0, 240.0] {
            let p = pixel(&image, &scene, (x, f64::from(y)));
            assert_eq!(p, fond(&app), "un repère ou un cadre en ({x}, {y})");
        }
    }
    let toast = app.ui.current_toast.as_ref().expect("un compte-rendu");
    assert!(
        toast.message.contains("selection.png exporté"),
        "{}",
        toast.message
    );
}

/// **Sans sélection, tout le tableau** : les trois photos — de -50 à 350, quatre cents unités —,
/// bord à bord : une photo ne peint rien hors de sa boîte. Une carte de texte en plus, et la
/// marge devient la portée exacte de sa lueur, de chaque côté.
#[test]
fn test_export_png_1_sans_selection_tout_le_tableau() {
    let dossier = Dossier::nouveau("export-png-tout");
    let mut app = trois_photos(&dossier);
    let scene = preparer(&app).expect("un tableau");
    assert_eq!((scene.largeur, scene.hauteur), (400, 100), "bord à bord");
    // Par le chemin du bouton, une fois le nom choisi : le nom dit l'image.
    let chemin = dossier.join("tout.png");
    app.exporter_vers(chemin.clone());
    attendre_l_export(&mut app);

    let image = relire(&chemin);
    assert_eq!(pixel(&image, &scene, (0.0, 0.0)), [220, 30, 30]);
    assert_eq!(pixel(&image, &scene, (150.0, 0.0)), [30, 200, 60]);
    assert_eq!(pixel(&image, &scene, (300.0, 0.0)), [40, 60, 230]);

    let board = app.store.project.active_board_id.clone();
    let carte = glucose_core::types::Annotation::text("t", 0.0, 200.0, "Une légende");
    let enregistre = carte.bounds().top + carte.bounds().height;
    app.store.add_annotation(&board, carte);
    app.store.clear_selection();
    // Jamais passée à l'écran, elle est plus basse que son texte : l'image prend ce qu'elle montre.
    let polices = (
        &app.renderer.typography,
        &app.renderer.math,
        &app.renderer.mises_en_page,
    );
    let posee = app
        .store
        .active_board()
        .expect("le tableau")
        .annotations
        .last()
        .expect("la carte");
    let montree =
        crate::renderer::card::boite_montree(polices, posee, None, &[]).expect("un texte");
    let bas = montree.bottom();
    assert!(bas > enregistre, "{bas} sous {enregistre}");
    let marge = crate::renderer::export::debord(1.0);
    assert!(marge > 0.0);
    let scene = preparer(&app).expect("un tableau");
    assert_eq!(scene.largeur, (400.0 + 2.0 * marge).ceil() as u32);
    assert_eq!(scene.hauteur, ((bas + 50.0) + 2.0 * marge).ceil() as u32);
}

/// **Les bandes se recousent sans couture** : la même scène, écrite d'une seule bande ou par
/// bandes de sept rangées, donne les mêmes pixels, au bit près.
#[test]
fn test_export_png_1_les_bandes_se_recousent_sans_couture() {
    let dossier = Dossier::nouveau("export-png-bandes");
    let mut app = trois_photos(&dossier);
    // Des rangées qui diffèrent : trois photos unies alignées donnent des rangées toutes
    // pareilles, et une bande recopiée partout ne se verrait pas. Une carte dessous, et sa lueur.
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        glucose_core::types::Annotation::text("t", 20.0, 90.0, "Une légende\nsur deux lignes"),
    );
    app.store.clear_selection();
    let mut images = Vec::new();
    for (nom, rangees) in [("une.png", None), ("bandes.png", Some(7u64))] {
        let scene = preparer(&app).expect("un tableau");
        let surface = rangees.map_or(u64::MAX, |r| r * u64::from(scene.largeur));
        let peintre = Peintre {
            theme: app.renderer.theme.clone(),
            atelier: app.renderer.magasin.atelier.a_partager(),
        };
        let chemin = dossier.join(nom);
        let ici = chemin.clone();
        let en_cours = lancer_le_travail(None, move |rangees: Avancee<'_>| {
            ecrire(scene, peintre, &ici, surface, rangees)
        });
        let debut = Instant::now();
        let fini = loop {
            assert!(debut.elapsed() < Duration::from_secs(120), "ne finit pas");
            if let Some(Nouvelle::Fini(f)) =
                en_cours.try_iter().collect::<Vec<_>>().into_iter().last()
            {
                break f;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert!(fini.is_ok(), "{fini:?}");
        images.push(relire(&chemin));
    }
    assert!(images[0] == images[1], "les bandes ont une couture");
}

/// **Un export qui échoue ne laisse rien**, et le dit : un dossier qui n'existe pas.
#[test]
fn test_export_png_1_un_echec_ne_laisse_rien_et_se_dit() {
    let dossier = Dossier::nouveau("export-png-echec");
    let mut app = trois_photos(&dossier);
    let chemin = dossier.join("n-existe-pas").join("image.png");
    app.exporter_en_image(chemin.clone());
    attendre_l_export(&mut app);
    assert!(!chemin.exists());
    let toast = app.ui.current_toast.as_ref().expect("un compte-rendu");
    assert!(
        toast.message.contains("n'a pas pu s'écrire"),
        "{}",
        toast.message
    );
}

/// Un tableau vide n'a rien à exporter, et le dit.
#[test]
fn test_export_png_1_un_tableau_vide_le_dit() {
    let mut app = app();
    assert!(preparer(&app).is_none());
    app.exporter_en_image(std::env::temp_dir().join("glucose-jamais-ecrite.png"));
    assert!(app.attentes.export.is_none());
    let toast = app.ui.current_toast.as_ref().expect("un compte-rendu");
    assert!(
        toast.message.contains("Rien à exporter"),
        "{}",
        toast.message
    );
}

/// Le nom dit le format : `.png` est une image, et c'est le repli d'un nom sans extension.
#[test]
fn test_export_png_1_le_nom_dit_l_image() {
    use super::super::{destination, Format};
    assert_eq!(Format::du_chemin(Path::new("x.PNG")), Some(Format::Png));
    let (chemin, format) = destination(PathBuf::from("planche"));
    assert_eq!(
        (chemin, format),
        (PathBuf::from("planche.png"), Format::Png)
    );
}

/// Un damier d'un pixel, `cote` × `cote`, écrit dans le dossier et posé en 100 × 100 à l'origine :
/// à 100 %, il en perd ; aux originaux, il sort tel quel.
fn poser_un_damier(app: &mut GlucoseApp, dossier: &Dossier, cote: u32) {
    let fichier = dossier.join("damier.png");
    image::RgbaImage::from_fn(cote, cote, |x, y| {
        let v = if (x + y) % 2 == 0 { 0 } else { 255 };
        image::Rgba([v, v, v, 255])
    })
    .save(&fichier)
    .expect("un damier d'épreuve");
    let board = app.store.project.active_board_id.clone();
    let mut img = BoardImage::new("damier", 0.0, 0.0, 100.0, 100.0);
    (img.original_width, img.original_height) = (f64::from(cote), f64::from(cote));
    app.disque
        .objets
        .poser_un_fichier(&fichier.to_string_lossy());
    img.src = Some(fichier.to_string_lossy().into_owned());
    app.store.add_image(&board, img);
    app.store.clear_selection();
}

/// **À 100 %, ou aux originaux** (fiche 207) : une photo de 200 pixels montrée en 100 unités —
/// la question se pose, dit les deux tailles ; aux originaux, le damier se relit pixel pour
/// pixel ; à 100 %, l'image garde la taille du tableau ; « Annuler » n'écrit rien.
#[test]
fn taille_207_une_photo_reduite_fait_choisir_la_taille() {
    use crate::ui::question::{Reponse, Suite};
    let dossier = Dossier::nouveau("export-png-originaux");
    let mut app = app();
    poser_un_damier(&mut app, &dossier, 200);
    let scene = preparer(&app).expect("un tableau");
    assert_eq!(taille::aux_originaux(&scene), Some((200, 200)));

    let exporter = |app: &mut GlucoseApp, nom: &str, reponse: Reponse| {
        let chemin = dossier.join(nom);
        app.exporter_vers(chemin.clone());
        let (question, suite) = app.ui.question.clone().expect("la taille se demande");
        assert_eq!(suite, Suite::ExporterEnImage(chemin.clone()));
        let dit = |r| {
            question
                .precisions
                .iter()
                .find(|(p, _)| *p == r)
                .map(|(_, p)| p.texte.clone())
        };
        assert_eq!(dit(Reponse::Choix(0)).as_deref(), Some("100 × 100 pixels"));
        assert_eq!(dit(Reponse::Choix(1)).as_deref(), Some("200 × 200 pixels"));
        app.repondre_a_la_question(Some(reponse));
        attendre_l_export(app);
        chemin
    };
    let originaux = relire(&exporter(&mut app, "originaux.png", Reponse::Choix(1)));
    assert_eq!(originaux.dimensions(), (200, 200));
    for (x, y) in [(0, 0), (1, 0), (57, 101), (199, 199)] {
        let attendu = if (x + y) % 2 == 0 { 0 } else { 255 };
        assert_eq!(
            originaux.get_pixel(x, y).0,
            [attendu; 3],
            "le pixel ({x}, {y})"
        );
    }
    let cent = relire(&exporter(&mut app, "cent.png", Reponse::Choix(0)));
    assert_eq!(
        cent.dimensions(),
        (100, 100),
        "à 100 %, la taille du tableau"
    );
    let annule = exporter(&mut app, "annule.png", Reponse::Annuler);
    assert!(!annule.exists(), "Annuler n'écrit rien");
}

/// **L'échelle des originaux compte la fenêtre visible** d'une photo recadrée : 400 pixels dont
/// la moitié gauche se montre en 100 unités de large, c'est deux pixels par unité, pas quatre ;
/// une photo agrandie, elle, ne fait jamais descendre sous 100 %.
#[test]
fn taille_207_le_recadrage_compte() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    // Une photo plus petite que sa boîte ne fait jamais descendre sous 100 %.
    let mut petite = BoardImage::new("petite", 200.0, 0.0, 100.0, 100.0);
    (petite.original_width, petite.original_height) = (50.0, 50.0);
    app.store.add_image(&board, petite);
    app.store.clear_selection();
    let scene = preparer(&app).expect("un tableau");
    assert_eq!(taille::echelle_des_originaux(&scene), 1.0);
    assert_eq!(taille::aux_originaux(&scene), None, "rien à choisir");
    let mut img = BoardImage::new("coupee", 0.0, 0.0, 100.0, 200.0);
    (img.original_width, img.original_height) = (400.0, 400.0);
    img.crop = glucose_core::types::Recadrage::depuis_les_marges(0.0, 0.0, 0.5, 0.0);
    app.store.add_image(&board, img);
    app.store.clear_selection();
    let scene = preparer(&app).expect("un tableau");
    assert_eq!(taille::echelle_des_originaux(&scene), 2.0);
}
