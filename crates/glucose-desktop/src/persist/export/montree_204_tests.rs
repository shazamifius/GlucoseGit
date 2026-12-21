//! **Ce qui sort un tableau cadre ce qu'il dessine** (🐞 204, fiche 444) : un texte qu'une photo
//! verrouillée plafonnait se dessine en entier dès qu'elle n'est plus dans l'export ; l'image, le SVG,
//! les planches, l'ombre et la carte de la copie de secours prennent cette hauteur-là, et non celle du
//! document.

use super::png::{moteur, preparer, rendre_en_png, Scene};
use crate::app::GlucoseApp;
use crate::interactions::resize::tests::text_card;
use crate::renderer::export::debord;
use glucose_core::types::{Annotation, BoardImage};

/// La hauteur que la photo laissait au texte.
pub(crate) const PLAFONNEE: f64 = 120.0;

/// Trente paragraphes « t » dans 200 × 120, et la photo verrouillée « mur », juste dessous.
pub(crate) fn un_texte_plafonne() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    let long: Vec<String> = (1..=30).map(|i| format!("ligne {i}")).collect();
    let mut t = text_card("t", 0.0, 0.0, 200.0, &long.join("\n\n"));
    if let Annotation::Text { height, .. } = &mut t {
        *height = Some(PLAFONNEE);
    }
    app.store.add_annotation(&b, t);
    let mut mur = BoardImage::new("mur", 100.0, PLAFONNEE + 80.0, 400.0, 100.0);
    mur.locked = true;
    app.store.add_image(&b, mur);
    app.store.clear_selection();
    app
}

pub(crate) fn sans_la_photo() -> GlucoseApp {
    let mut app = un_texte_plafonne();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
    }
    app
}

/// La hauteur que son contenu demande, sans aucun mur.
pub(crate) fn demandee(app: &GlucoseApp) -> f64 {
    let r = &app.renderer;
    let tableau = app.store.active_board().expect("le tableau");
    let t = (tableau.annotations.iter().find(|a| a.id() == "t")).expect("le texte");
    let polices = (&r.typography, &r.math, &r.mises_en_page);
    let h = (crate::renderer::card::boite_montree(polices, t, None, &[]).expect("un texte")).height;
    assert!(h > 2.0 * PLAFONNEE, "il demande bien plus : {h}");
    h
}

fn haute_de(contenu: f64) -> u32 {
    (contenu + 2.0 * debord(1.0)).ceil() as u32
}

/// L'image dessinée par bandes de cinquante rangées : la hauteur enregistrée tient dans les premières.
fn dessiner(app: &GlucoseApp, scene: &Scene) -> image::RgbImage {
    let mut octets = Vec::new();
    let taille = (scene.vue, scene.largeur, scene.hauteur);
    let mut moteur = moteur(app.peintre_de_l_export());
    rendre_en_png(
        &mut moteur,
        &scene.store,
        taille,
        50,
        &mut octets,
        &mut |_| Ok(()),
    )
    .expect("dessinée");
    image::load_from_memory(&octets).expect("un PNG").to_rgb8()
}

#[test]
fn bug_204_la_photo_partie_le_texte_s_exporte_entier() {
    let app = sans_la_photo();
    let h = demandee(&app);
    let scene = preparer(&app).expect("un tableau");
    assert_eq!(scene.hauteur, haute_de(h), "le cadre est le montré");
    // Et ses dernières lignes y sont, loin sous la hauteur enregistrée.
    let image = dessiner(&app, &scene);
    let marge = debord(1.0);
    let rangees = (marge + h - 60.0) as u32..(marge + h - 5.0) as u32;
    let colonnes = (marge + 5.0) as u32..(marge + 100.0) as u32;
    let encre = rangees
        .flat_map(|y| colonnes.clone().map(move |x| (x, y)))
        .filter(|&(x, y)| image.get_pixel(x, y).0.iter().all(|c| *c > 120))
        .count();
    assert!(encre > 20, "les dernières lignes : {encre} pixels d'encre");
    // Le document, lui, n'a pas bougé.
    let t = &app.store.active_board().expect("le tableau").annotations[0];
    assert_eq!(t.rect().expect("sa boîte").height, PLAFONNEE);
}

#[test]
fn bug_204_choisi_sans_sa_photo_il_s_exporte_entier() {
    let mut app = un_texte_plafonne();
    app.store.set_selected_annotation_ids(vec!["t".into()]);
    let scene = preparer(&app).expect("une sélection");
    assert_eq!(scene.hauteur, haute_de(demandee(&app)));
}

#[test]
fn bug_204_avec_sa_photo_il_s_arrete_au_mur() {
    let app = un_texte_plafonne();
    let scene = preparer(&app).expect("un tableau");
    assert_eq!(
        scene.hauteur,
        haute_de(PLAFONNEE + 130.0),
        "le bas de la photo"
    );
}

/// **Ce que coûte la hauteur montrée, par export et par copie de secours** : 10 000 textes, tous
/// plus hauts que leur boîte. `cargo test -p glucose-desktop --lib -- --ignored --nocapture mesure_204`.
#[test]
#[ignore = "une mesure"]
fn mesure_204_le_cout_par_export() {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    for i in 0..10_000_u32 {
        let (x, y) = (f64::from(i % 100) * 300.0, f64::from(i / 100) * 200.0);
        let texte = format!("Le texte {i}, long de quelques lignes, **gras** et simple. ");
        let mut t = text_card(&format!("t{i}"), x, y, 240.0, &texte.repeat(3));
        if let Annotation::Text { height, .. } = &mut t {
            *height = Some(20.0);
        }
        app.store.add_annotation(&b, t);
    }
    let r = &app.renderer;
    let mesurer = |nom: &str, geste: &dyn Fn()| {
        let mut temps: Vec<f64> = (0..101)
            .map(|_| {
                r.mises_en_page.nouvelle_image();
                r.mises_en_page.nouvelle_image();
                let d = std::time::Instant::now();
                geste();
                d.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        let premiere = temps.remove(0);
        temps.sort_by(f64::total_cmp);
        println!(
            "{nom} : première {premiere:.2} ms, médiane {:.2} ms, p99 {:.2} ms",
            temps[50], temps[98]
        );
    };
    mesurer("copie de secours", &|| {
        std::hint::black_box(r.projet_tel_que_montre(&app.store.project));
    });
    mesurer("copie de l'export, sans la hauteur", &|| {
        std::hint::black_box(app.store.copie_a_exporter(false));
    });
    mesurer("copie de l'export, avec", &|| {
        std::hint::black_box(r.telle_que_montree(app.store.copie_a_exporter(false)));
    });
}
