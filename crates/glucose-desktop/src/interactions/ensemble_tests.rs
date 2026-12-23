//! L'adresse d'un tableau de Pinterest, collée ou glissée : ses épingles rangées dans une membrane à son nom.
//!
//! Chaque épreuve passe par l'entrée réelle, le collage ou la livraison d'un dépôt ; aucune n'atteint le réseau.

use crate::app::GlucoseApp;
use crate::plateforme::moisson::{Depot, Moisson, Recu};
use glucose_core::types::Annotation;

const TABLEAU: &str = "https://www.pinterest.com/ana/salon/";

fn page(i: u32) -> String {
    format!("https://www.pinterest.com/pin/{i}/")
}

/// Six épingles, dont une n'est pas venue.
fn six_epingles() -> Moisson {
    let recu = |i: u32| {
        let mut pixmap = tiny_skia::Pixmap::new(40 + i, 30).expect("pixmap");
        pixmap.fill(tiny_skia::Color::from_rgba8(30, 200, 30, 255));
        let octets = pixmap.encode_png().expect("png");
        let recu = Recu::nouveau(&format!("{i}.png"), octets).expect("un reçu");
        recu.venu_de(Some(page(i)))
    };
    Moisson {
        recus: (0..5).map(recu).collect(),
        illisibles: 1,
        remarque: Some("les plus récentes".into()),
        ensemble: Some("Salon".into()),
        ..Moisson::default()
    }
}

fn recherche(_: &[String]) -> Result<Moisson, String> {
    Ok(six_epingles())
}

fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app.store.journal.clear();
    app
}

/// Cinq photos, chacune sur sa page, dans la seule membrane, qui s'appelle « Salon » ; rien d'autre.
fn verifier(app: &GlucoseApp) {
    let b = app.store.active_board().expect("un tableau");
    let [Annotation::Membrane { id, text, .. }] = &b.annotations[..] else {
        panic!("une membrane seule : {:?}", b.annotations);
    };
    assert_eq!(text.as_deref(), Some("Salon"));
    let pages: Vec<_> = b.images.iter().map(|i| i.source_url.clone()).collect();
    assert_eq!(pages, (0..5).map(|i| Some(page(i))).collect::<Vec<_>>());
    for (rang, image) in b.images.iter().enumerate() {
        assert_eq!(image.membrane_id.as_ref(), Some(id));
        let couvre = |autre: &glucose_core::types::BoardImage| image.rect().overlaps(autre.rect());
        assert!(
            !b.images[rang + 1..].iter().any(couvre),
            "elles se couvrent"
        );
    }
    assert!(app.vol.cible().is_some(), "la vue va voir la membrane");
    assert_eq!(app.store.selected_annotation_ids, [id.as_str()]);
    let dit = app.ui.toast_message().expect("un message");
    assert_eq!(dit, "5 éléments posés, 1 illisible — les plus récentes");
}

#[test]
fn ensemble_un_tableau_colle_pose_ses_epingles_rangees_en_un_geste() {
    let mut app = app();
    app.depot.relances.recherche_de_page = recherche;
    let board = app.store.project.active_board_id.clone();
    app.coller_un_texte(&board, (100.0, 200.0), TABLEAU);
    let gestes = app.store.undo_depth();
    let fin = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !app.depot.en_chemin.is_empty() {
        assert!(std::time::Instant::now() < fin, "rien n'arrive");
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.relever_les_depots();
    }
    verifier(&app);
    assert_eq!(app.store.undo_depth(), gestes + 1, "un seul geste");
    assert!(app.store.undo());
    let b = app.store.active_board().expect("un tableau");
    assert!(b.images.is_empty());
    assert!(
        matches!(&b.annotations[..], [Annotation::Text { text, .. }] if text.contains(TABLEAU)),
        "Ctrl+Z rend le lien, et lui seul"
    );
}

#[test]
fn ensemble_un_tableau_glisse_pose_ses_epingles_rangees_en_un_geste() {
    let mut app = app();
    app.recevoir_le_depot(Depot::Pose {
        numero: None,
        moisson: six_epingles().into(),
    });
    verifier(&app);
    assert_eq!(app.store.undo_depth(), 1, "un seul geste");
    assert!(app.store.undo());
    let b = app.store.active_board().expect("un tableau");
    assert!(b.images.is_empty() && b.annotations.is_empty());
}
