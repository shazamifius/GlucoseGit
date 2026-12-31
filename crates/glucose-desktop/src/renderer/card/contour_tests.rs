//! CONTOUR-1 à l'écran, par le vrai rendu : la forme, le trait, le halo, sur les deux voies et dans l'export.

use crate::app::GlucoseApp;
use crate::renderer::halo::tests::rendus_de_l_application;
use glucose_core::store::Entourage;
use glucose_core::types::{Annotation, Contour, Viewport};
use tiny_skia::Pixmap;

/// Le coin du bloc à l'écran, et sa taille : à l'échelle 1, ses unités sont des pixels.
const COIN: (u32, u32) = (200, 150);
const TAILLE: (u32, u32) = (240, 120);

/// Un texte rose, seul, choisi puis entouré ainsi.
fn bloc(voulus: &[Entourage]) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let tableau = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
    }
    let vue = Viewport {
        scale: 1.0,
        x: f64::from(COIN.0),
        y: f64::from(COIN.1),
    };
    app.store.set_viewport(&tableau, vue);
    let mut texte = Annotation::text("t", 0.0, 0.0, "mot");
    if let Annotation::Text {
        width,
        height,
        color,
        ..
    } = &mut texte
    {
        (*width, *height) = (Some(f64::from(TAILLE.0)), Some(f64::from(TAILLE.1)));
        *color = Some("#f472b6".into());
    }
    app.store.add_annotation(&tableau, texte);
    entourer(&mut app, voulus);
    app.ui.current_toast = None;
    app
}

fn entourer(app: &mut GlucoseApp, voulus: &[Entourage]) {
    app.store.set_selected_annotation_ids(vec!["t".into()]);
    for v in voulus {
        app.store.entourer_la_selection(*v);
    }
    app.store.clear_selection();
}

/// Le pixel à cette place du bloc.
fn pixel(image: &Pixmap, (x, y): (i32, i32)) -> [u8; 3] {
    let (x, y) = (COIN.0 as i32 + x, COIN.1 as i32 + y);
    let p = image.pixel(x as u32, y as u32).expect("dans l'écran");
    [p.red(), p.green(), p.blue()]
}

fn octets(c: tiny_skia::Color) -> [u8; 3] {
    let c = c.to_color_u8();
    [c.red(), c.green(), c.blue()]
}

const CARRE: Entourage = Entourage::Contour(Contour::Carre);
const POINTILLE: Entourage = Entourage::Contour(Contour::Pointille);
const NU: Entourage = Entourage::Contour(Contour::Nu);
const SANS_HALO: Entourage = Entourage::Halo(false);

/// **Carré, le papier va jusqu'au coin** ; rond, c'est encore la lueur. Et la découpe de la lueur, confiée à la carte graphique,
/// a le même rayon que le papier : aucun liseré ne reste entre les deux.
#[test]
fn contour_709_carre_le_papier_et_la_lueur_ont_le_meme_coin() {
    let mut rond = bloc(&[]);
    let papier = octets(rond.renderer.theme.card_paper);
    let (image, lueurs) = rendus_de_l_application(&mut rond);
    assert_ne!(
        pixel(&image, (4, 4)),
        papier,
        "le coin rond laisse voir la lueur"
    );
    assert_eq!(lueurs[0].rayon, super::super::CORNER_RADIUS);
    // Le même bloc devient carré dans la même application : sa tuile et sa texture se refont.
    entourer(&mut rond, &[CARRE]);
    let (image, lueurs) = rendus_de_l_application(&mut rond);
    assert_eq!(pixel(&image, (4, 4)), papier);
    assert_eq!(lueurs[0].rayon, 0.0);
    let dehors = pixel(&image, (-1, -1));
    let toile = octets(rond.renderer.theme.bg_canvas);
    assert!(
        dehors[0] > toile[0] + 8,
        "la lueur touche le trait : {dehors:?}"
    );
}

/// **Le halo éteint**, rien ne luit, sur aucune voie ; désigné par une flèche, il luit encore. La couleur choisie va au trait.
#[test]
fn contour_709_sans_halo_la_couleur_va_au_trait() {
    let mut app = bloc(&[CARRE, SANS_HALO]);
    let (image, lueurs) = rendus_de_l_application(&mut app);
    assert!(lueurs.is_empty());
    let toile = octets(app.renderer.theme.bg_canvas);
    assert_eq!(pixel(&image, (-3, 61)), toile, "rien autour");
    let rose = pixel(&image, (0, 61));
    assert!(rose[0] > rose[1] + 40, "le trait est rose : {rose:?}");
    let ann = app
        .store
        .project
        .annotation(app.store.active_board_id(), "t");
    let ann = ann.expect("le texte");
    let designe = crate::renderer::halo::Eclat::de(ann, &[("t".to_string(), 1.0)]);
    assert!(designe.alpha(0.0) > 0);
    // Avec son halo, le trait est gris : une seule chose est en couleur.
    let mut app = bloc(&[CARRE]);
    let gris = pixel(&rendus_de_l_application(&mut app).0, (0, 61));
    assert!(gris[0].abs_diff(gris[1]) < 12, "{gris:?}");
}

/// **Nu, ni papier, ni trait, ni lueur** — et sa couleur est son encre. Le papier revient le temps d'écrire.
#[test]
fn contour_709_nu_il_ne_reste_que_les_mots() {
    let mut app = bloc(&[NU]);
    let (image, lueurs) = rendus_de_l_application(&mut app);
    let toile = octets(app.renderer.theme.bg_canvas);
    assert!(lueurs.is_empty());
    for ou in [(200, 61), (0, 61), (120, 0)] {
        assert_eq!(pixel(&image, ou), toile, "{ou:?}");
    }
    app.start_text_edit("t".into(), "mot".into());
    let (image, _) = rendus_de_l_application(&mut app);
    let papier = octets(app.renderer.theme.card_paper);
    assert_eq!(pixel(&image, (200, 61)), papier);
    // Et tout ce qui demande s'il en a un le sait : ses points effacés, ses liens, la frappe qui ne repeint que ses lignes.
    let texte = app.store.active_board().expect("un tableau");
    let texte = texte.annotations.iter().find(|a| a.id() == "t");
    let (texte, papier) = (
        texte.expect("le bloc"),
        super::super::papier(&app.renderer.theme),
    );
    assert!(papier.de(texte, None).is_none());
    assert!(papier.de(texte, app.editing_session.as_ref()).is_some());
}

/// **« Texte nu » ne défait pas un contour choisi** : un carré garde son papier, un rond qu'on a voulu aussi ; rendu au réglage, il
/// le perd.
#[test]
fn contour_709_un_contour_choisi_l_emporte_sur_le_reglage() {
    let rond = Entourage::Contour(Contour::Rond);
    let cas: [(&[Entourage], bool); 4] = [
        (&[CARRE], true),
        (&[rond], true),
        (&[], false),
        (&[rond, Entourage::Libre], false),
    ];
    for (voulus, vetu) in cas {
        let mut app = bloc(voulus);
        app.renderer.theme.texte_nu = true;
        let (image, lueurs) = rendus_de_l_application(&mut app);
        let theme = &app.renderer.theme;
        let fond = if vetu {
            theme.card_paper
        } else {
            theme.bg_canvas
        };
        assert_eq!(pixel(&image, (200, 61)), octets(fond), "{voulus:?}");
        assert_eq!(lueurs.len(), usize::from(vetu), "{voulus:?}");
    }
}

/// **Le pointillé alterne** le long du haut, et son dernier vide finit où commence son premier tiret.
#[test]
fn contour_709_le_pointille_alterne_et_se_referme() {
    let mut app = bloc(&[POINTILLE]);
    let (image, _) = rendus_de_l_application(&mut app);
    let papier = octets(app.renderer.theme.card_paper);
    let haut: Vec<bool> = (36..204)
        .map(|x| pixel(&image, (x, 0))[0] > papier[0] + 40)
        .collect();
    let changements = haut.windows(2).filter(|p| p[0] != p[1]).count();
    // 168 pixels, un motif de 14 environ : douze tirets, donc de 22 à 25 changements.
    assert!((22..=25).contains(&changements), "{changements}");
}

/// **L'export dit les quatre** : un carré plein, un pointillé en tirets ronds, rien pour un nu, et aucun flou sans halo.
#[test]
fn contour_709_l_export_les_trace_aussi() {
    let svg = |voulus: &[Entourage]| {
        let app = bloc(voulus);
        let photos = crate::persist::export::svg::Photos::Originaux;
        app.rendre_le_svg(photos).expect("un SVG")
    };
    let compte = |s: &str, mot: &str| s.matches(mot).count();
    let (rond, carre, pointille, nu) = (svg(&[]), svg(&[CARRE]), svg(&[POINTILLE]), svg(&[NU]));
    let traits = [&rond, &carre, &pointille, &nu].map(|s| compte(s, r#"fill="none""#));
    assert_eq!(traits, [0, 1, 1, 0]);
    assert_eq!(compte(&carre, "stroke-dasharray"), 0);
    assert_eq!(compte(&pointille, r#"stroke-linecap="round""#), 1);
    let sans = svg(&[CARRE, SANS_HALO]);
    assert_eq!(
        [&carre, &nu, &sans].map(|s| compte(s, "<filter ")),
        [1, 0, 0]
    );
}
