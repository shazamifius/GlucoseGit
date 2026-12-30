//! Les photos du SVG, à 100 % ou aux originaux (fiche 210) ; l'export SVG sur son fil (fiche 211).

use super::{question, reduire};
use crate::app::GlucoseApp;
use crate::epreuve::{attendre_l_export, Dossier};
use crate::persist::export::png::preparer;
use crate::persist::export::Format;
use crate::renderer::svg::base64;
use crate::ui::question::{Reponse, Suite};
use glucose_core::types::BoardImage;
use std::path::Path;

/// Une photo de 400 × 400 pixels de bruit — lourde, comme une vraie —, `alpha` partout.
fn bruit(alpha: u8) -> image::RgbaImage {
    let mut graine: u32 = 7;
    image::RgbaImage::from_fn(400, 400, |_, _| {
        graine = graine.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        let [a, b, c, _] = graine.to_le_bytes();
        image::Rgba([a, b, c, alpha])
    })
}

/// Cette image en PNG.
fn en_png(img: &image::RgbaImage) -> Vec<u8> {
    let mut sortie = Vec::new();
    let curseur = &mut std::io::Cursor::new(&mut sortie);
    img.write_to(curseur, image::ImageFormat::Png)
        .expect("encodée");
    sortie
}

/// La photo de 400 pixels, posée à `cote` unités.
fn posee(cote: f64) -> BoardImage {
    let mut img = BoardImage::new("photo", 0.0, 0.0, cote, cote);
    (img.original_width, img.original_height) = (400.0, 400.0);
    img
}

/// **Réduite à sa densité, en JPEG si opaque, en PNG si transparente** ; montrée à sa taille ou
/// plus grande, une GIF, ou une photo que la réduire n'allégerait pas : ses octets restent.
#[test]
fn photos_210_une_photo_se_reduit_aux_pixels_qu_on_voit() {
    let opaque = en_png(&bruit(255));
    let reduite = reduire(&posee(100.0), &opaque).expect("réduite");
    assert!(reduite.starts_with(&[0xFF, 0xD8, 0xFF]), "opaque : un JPEG");
    let relue = image::load_from_memory(&reduite).expect("lisible");
    assert_eq!(
        (relue.width(), relue.height()),
        (100, 100),
        "un pixel par unité"
    );
    assert!(reduite.len() < opaque.len());

    let transparente = en_png(&bruit(128));
    let reduite = reduire(&posee(200.0), &transparente).expect("réduite");
    assert!(
        reduite.starts_with(&[0x89, b'P', b'N', b'G']),
        "transparente : un PNG"
    );
    let relue = image::load_from_memory(&reduite).expect("lisible");
    assert_eq!((relue.width(), relue.height()), (200, 200));

    assert_eq!(reduire(&posee(400.0), &opaque), None, "à sa taille");
    assert_eq!(reduire(&posee(800.0), &opaque), None, "agrandie : jamais");
    let mut gif = Vec::new();
    let curseur = &mut std::io::Cursor::new(&mut gif);
    image::DynamicImage::ImageRgba8(bruit(255))
        .write_to(curseur, image::ImageFormat::Gif)
        .expect("encodée");
    assert_eq!(
        reduire(&posee(100.0), &gif),
        None,
        "animée, réduite elle ne le serait plus"
    );
    let mut compresse = Vec::new();
    let encodeur = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut compresse, 10);
    image::DynamicImage::ImageRgba8(bruit(255))
        .to_rgb8()
        .write_with_encoder(encodeur)
        .expect("encodée");
    assert_eq!(
        reduire(&posee(380.0), &compresse),
        None,
        "un JPEG très compressé, à peine réduit, pèserait plus lourd : il garde ses octets"
    );
}

/// Une application dont le tableau porte la photo de bruit, écrite dans `dossier`, posée à
/// `cote` unités ; et ses octets.
fn application(dossier: &Path, cote: f64) -> (GlucoseApp, Vec<u8>) {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    let fichier = dossier.join("bruit.png");
    let octets = en_png(&bruit(255));
    std::fs::write(&fichier, &octets).expect("écrite");
    let board = app.store.project.active_board_id.clone();
    let mut img = posee(cote);
    img.src = Some((app.disque.objets).poser_un_fichier(&fichier.to_string_lossy()));
    app.store.add_image(&board, img);
    app.store.clear_selection();
    (app, octets)
}

/// **Par la vraie application** : exporter en SVG un tableau dont une photo est réduite pose la
/// question — les deux réponses et leurs pixels, Entrée sur les originaux ; « À 100 % » écrit
/// la photo réduite, « Aux originaux » ses octets ; un tableau sans photo réduite s'écrit sans
/// rien demander.
#[test]
fn photos_210_l_export_svg_demande_ses_photos() {
    let dossier = Dossier::nouveau("photos-210");
    let (mut app, octets) = application(&dossier, 100.0);
    let svg = dossier.join("tableau.svg");
    let originaux = format!("base64,{}\"", base64(&octets));

    app.exporter_vers(svg.clone());
    let Some((q, suite)) = app.ui.question.clone() else {
        panic!("la question se pose");
    };
    assert_eq!(suite, Suite::ExporterLesPhotos(svg.clone(), Format::Svg));
    assert_eq!(
        q.choix[q.focus].1,
        Reponse::Choix(1),
        "Entrée garde les originaux"
    );
    let dit = |r: usize| q.precisions[r].1.texte.clone();
    assert_eq!(dit(0), "10 000 pixels", "100 × 100");
    assert_eq!(dit(1), "160 000 pixels", "400 × 400");
    assert!(
        !std::fs::exists(&svg).expect("lisible"),
        "rien d'écrit avant la réponse"
    );

    app.repondre_a_la_question(Some(Reponse::Choix(0)));
    attendre_l_export(&mut app);
    let ecrit = std::fs::read_to_string(&svg).expect("écrit à 100 %");
    let reduite = reduire(&posee(100.0), &octets).expect("réduite");
    assert!(
        ecrit.contains(&format!("base64,{}\"", base64(&reduite))),
        "la photo réduite"
    );
    assert!(!ecrit.contains(&originaux));

    app.exporter_vers(svg.clone());
    app.repondre_a_la_question(Some(Reponse::Choix(1)));
    attendre_l_export(&mut app);
    let ecrit = std::fs::read_to_string(&svg).expect("écrit aux originaux");
    assert!(ecrit.contains(&originaux), "les octets d'origine");

    let page = dossier.join("reduite.html");
    app.exporter_vers(page.clone());
    app.repondre_a_la_question(Some(Reponse::Choix(0)));
    attendre_l_export(&mut app);
    let ecrit = std::fs::read_to_string(&page).expect("la page à 100 %");
    assert!(
        ecrit.contains(&format!("base64,{}\"", base64(&reduite))),
        "la page aussi"
    );

    let (mut app, octets) = application(&dossier, 400.0);
    let board = app.store.project.active_board_id.clone();
    let mut video = BoardImage::new("film", 900.0, 0.0, 100.0, 100.0);
    (video.original_width, video.original_height, video.is_video) = (1920.0, 1080.0, true);
    app.store.add_image(&board, video);
    app.store.clear_selection();
    let page = dossier.join("tableau.html");
    app.exporter_vers(page.clone());
    assert!(
        app.ui.question.is_none(),
        "aucune photo réduite — une vidéo serrée n'en est pas une : rien à demander"
    );
    attendre_l_export(&mut app);
    let ecrit = std::fs::read_to_string(&page).expect("la page, écrite tout de suite");
    assert!(ecrit.contains(&format!("base64,{}\"", base64(&octets))));
}

/// **La question dit le format, et les pixels comptés par la scène** — les vidéos à part.
#[test]
fn photos_210_la_question_dit_le_format_et_les_pixels() {
    let dossier = Dossier::nouveau("photos-210-q");
    let (mut app, _) = application(&dossier, 200.0);
    let board = app.store.project.active_board_id.clone();
    let mut video = BoardImage::new("film", 900.0, 0.0, 100.0, 100.0);
    (video.original_width, video.original_height, video.is_video) = (1920.0, 1080.0, true);
    app.store.add_image(&board, video);
    app.store.clear_selection();
    let scene = preparer(&app).expect("une scène");
    assert_eq!(
        scene.store.les_pixels_des_photos(),
        (40_000.0, 160_000.0),
        "la vidéo n'est pas comptée"
    );
    let q = question(Format::Html, (12_400_000.0, 48_000_000.0));
    assert_eq!(q.titre, "Exporter en page web");
    assert_eq!(q.precisions[0].1.texte, "12,4 millions de pixels");
    assert_eq!(q.precisions[1].1.texte, "48 millions de pixels");
    let q = question(Format::Svg, (400.0, 840_000.0));
    assert_eq!(q.titre, "Exporter en SVG");
    assert_eq!(q.precisions[0].1.texte, "400 pixels");
    assert_eq!(q.precisions[1].1.texte, "840 000 pixels");
    let q = question(Format::Svg, (1_005.0, 0.0));
    assert_eq!(q.precisions[0].1.texte, "1 005 pixels");
}

/// **L'export SVG se fait sur son fil** (fiche 211) : l'appel rend la main tout de suite, un
/// export en cours ; redemander, c'est demander s'il faut l'arrêter (fiche 208) ; à la fin, le
/// fichier est là et le message nomme le format.
#[test]
fn fil_211_l_export_svg_se_fait_sur_son_fil() {
    let dossier = Dossier::nouveau("fil-211");
    let (mut app, octets) = application(&dossier, 400.0);
    let svg = dossier.join("tableau.svg");
    app.exporter_vers(svg.clone());
    assert!(app.exporte_encore(), "le fil de l'export travaille");
    app.exporter_vers(dossier.join("autre.svg"));
    let titre = app.ui.question.as_ref().map(|(q, _)| q.titre.clone());
    assert_eq!(titre.as_deref(), Some("Un export est en cours"));
    app.ui.question = None;
    attendre_l_export(&mut app);
    let ecrit = std::fs::read_to_string(&svg).expect("écrit");
    assert!(ecrit.contains(&format!("base64,{}\"", base64(&octets))));
    assert!(!std::fs::exists(dossier.join("autre.svg")).expect("lisible"));
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    assert!(
        dit.is_some_and(|m| m.starts_with("tableau.svg exporté — Image vectorielle")),
        "le message nomme le format"
    );
}

/// **Arrêté, il n'écrit plus rien** : l'avancée refuse la première photo — personne n'attend
/// plus l'export —, et les suivantes ne se lisent ni ne se réduisent ; le SVG ne revient pas.
#[test]
fn fil_211_arrete_plus_aucune_photo_ne_se_reduit() {
    let dossier = Dossier::nouveau("fil-211-arret");
    let (mut app, _) = application(&dossier, 100.0);
    let board = app.store.project.active_board_id.clone();
    let src = app
        .store
        .active_board()
        .and_then(|b| b.images[0].src.clone());
    for x in [200.0, 400.0] {
        let mut img = posee(100.0);
        (img.id, img.x, img.src) = (format!("photo-{x}"), x, src.clone());
        app.store.add_image(&board, img);
    }
    app.store.clear_selection();
    let scene = preparer(&app).expect("une scène");
    let avec = (app.peintre_de_l_export(), &*app.disque.objets);
    let mut dites = Vec::new();
    let mut avancee = |n| {
        dites.push(n);
        Err(std::io::Error::from(std::io::ErrorKind::Interrupted))
    };
    let fin = super::super::le_svg(&scene, avec, (super::Photos::ACent, false), &mut avancee);
    assert!(fin.is_err(), "le SVG ne revient pas");
    assert_eq!(dites, vec![1], "une photo, puis plus rien");

    let avec = (app.peintre_de_l_export(), &*app.disque.objets);
    let mut dites = Vec::new();
    let mut avancee = |n| {
        dites.push(n);
        Ok(())
    };
    let fin = super::super::le_svg(&scene, avec, (super::Photos::ACent, false), &mut avancee);
    assert!(fin.is_ok());
    assert_eq!(
        dites,
        [1, 2, 3, 3],
        "chaque photo dite, puis une fois avant d'écrire"
    );
}

/// **Arrêté, un tableau sans photo ne s'écrit pas non plus** (🐞 486) : « Export arrêté » s'affichait, et le fichier naissait.
#[test]
fn bug_486_un_tableau_sans_photo_s_arrete_aussi() {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    let mot = glucose_core::types::Annotation::text("t", 0.0, 0.0, "Une carte");
    app.store.add_annotation(&board, mot);
    let scene = preparer(&app).expect("une scène");
    let demande = |attendu: bool| {
        let avec = (app.peintre_de_l_export(), &*app.disque.objets);
        let mut avancee = |_| match attendu {
            true => Ok(()),
            false => Err(std::io::Error::from(std::io::ErrorKind::Interrupted)),
        };
        let photos = (super::Photos::Originaux, false);
        super::super::le_svg(&scene, avec, photos, &mut avancee).is_ok()
    };
    assert!(demande(true), "attendu, il revient");
    assert!(!demande(false), "arrêté, il n'y a rien à écrire");
}

/// **Une photo de téléphone tenue debout se réduit debout** : ses pixels sont écrits en paysage, sa boîte est en portrait.
#[test]
fn debout_705_une_photo_debout_se_reduit_debout() {
    let octets = crate::renderer::photo::orientation::tests::jpeg_marque((640, 320), 6);
    let mut img = BoardImage::new("photo", 0.0, 0.0, 80.0, 160.0);
    (img.original_width, img.original_height) = (320.0, 640.0);
    let reduite = reduire(&img, &octets).expect("réduite");
    let lue = image::load_from_memory(&reduite)
        .expect("lisible")
        .to_luma8();
    assert_eq!(lue.dimensions(), (80, 160));
    assert!(lue.get_pixel(70, 80)[0] < 60 && lue.get_pixel(10, 80)[0] > 200);
}
