//! Fiche 202 : `Ctrl+V` d'une adresse pose sa page, par la même loi qu'une IA.
//!
//! Chaque épreuve passe par l'entrée réelle — le collage d'un texte, le relevé de la boucle —,
//! et la recherche est celle que l'épreuve fournit : aucune n'atteint le réseau.

use crate::app::GlucoseApp;
use crate::plateforme::moisson::{Moisson, Recu};
use crate::plateforme::sources::Apercu;
use glucose_core::types::Annotation;

const ADRESSE: &str = "https://exemple.fr/article";

fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app.store.journal.clear();
    app
}

fn png() -> Recu {
    let mut pixmap = tiny_skia::Pixmap::new(4, 2).expect("pixmap");
    pixmap.fill(tiny_skia::Color::from_rgba8(30, 200, 30, 255));
    Recu::nouveau("apercu.png", pixmap.encode_png().expect("png")).expect("un reçu")
}

fn apercu() -> Apercu {
    Apercu {
        adresse: ADRESSE.into(),
        titre: Some("Le titre".into()),
        description: Some("Ce que la page dit.".into()),
        photos: Vec::new(),
    }
}

/// Une page qui répond, avec son image.
fn avec_image(_: &[String]) -> Result<Moisson, String> {
    Ok(Moisson {
        recus: vec![png()],
        page: Some(apercu()),
        ..Moisson::default()
    })
}

/// Une page qui répond, sans image annoncée.
fn sans_image(_: &[String]) -> Result<Moisson, String> {
    Ok(Moisson {
        page: Some(apercu()),
        ..Moisson::default()
    })
}

fn muette(_: &[String]) -> Result<Moisson, String> {
    Err("exemple.fr : délai dépassé".into())
}

fn attendre(app: &mut GlucoseApp) {
    let fin = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !app.depot.en_chemin.is_empty() {
        assert!(std::time::Instant::now() < fin, "la page n'arrive pas");
        std::thread::sleep(std::time::Duration::from_millis(2));
        app.relever_les_depots();
    }
}

fn textes(app: &GlucoseApp) -> Vec<String> {
    let b = app.store.active_board().expect("un tableau");
    b.annotations
        .iter()
        .filter_map(|a| match a {
            Annotation::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Colle cette adresse en (100, 200), et rend le nombre de gestes d'avant.
fn coller(app: &mut GlucoseApp, texte: &str) -> usize {
    let board = app.store.project.active_board_id.clone();
    let gestes = app.store.undo_depth();
    app.coller_un_texte(&board, (100.0, 200.0), texte);
    gestes
}

/// **Le lien tout de suite, la page à sa place quand elle vient, dans le même geste** : l'image à son
/// coin, qui garde l'adresse, et sous elle la légende d'une IA — titre, domaine en lien, ce que
/// la page dit ; un `Ctrl+Z` retire le tout (fiche 523 : le lien seul est devenu un choix).
#[test]
fn page_202_une_adresse_collee_pose_son_lien_puis_sa_page() {
    let mut app = app();
    app.depot.relances.recherche_de_page = avec_image;
    let gestes = coller(&mut app, &format!("  {ADRESSE}\n"));
    assert_eq!(
        textes(&app),
        [format!("[{ADRESSE}]({ADRESSE})")],
        "le lien, cliquable"
    );
    assert_eq!(app.depot.en_chemin.len(), 1, "son marqueur");
    assert_eq!(app.marqueurs_d_arrivee()[0].monde, (100.0, 200.0));
    attendre(&mut app);

    let b = app.store.active_board().expect("un tableau");
    assert_eq!((b.annotations.len(), b.images.len()), (1, 1));
    let image = &b.images[0];
    assert_eq!(
        image.source_url.as_deref(),
        Some(ADRESSE),
        "le double-clic l'ouvre"
    );
    let r = image.rect();
    assert_eq!((r.left, r.top), (100.0, 200.0), "au coin du lien");
    assert!((r.width / r.height - 2.0).abs() < 1e-9, "à ses proportions");
    let legende = textes(&app).remove(0);
    assert_eq!(
        legende,
        format!("**Le titre**\n[exemple.fr]({ADRESSE})\n\nCe que la page dit.")
    );
    let Annotation::Text { y, .. } = &b.annotations[0] else {
        unreachable!()
    };
    assert!(*y > r.bottom(), "la légende sous l'image");
    assert_eq!(
        app.store.undo_depth(),
        gestes + 1,
        "le lien puis sa page : un seul collage (fiche 523)"
    );

    assert!(app.store.undo());
    assert!(textes(&app).is_empty(), "un seul Ctrl+Z retire tout");
    assert!(app.store.active_board().expect("").images.is_empty());
}

/// **Une page sans image est une page quand même** : sa légende seule, à la place du lien.
#[test]
fn page_202_une_page_sans_image_pose_sa_legende() {
    let mut app = app();
    app.depot.relances.recherche_de_page = sans_image;
    coller(&mut app, ADRESSE);
    attendre(&mut app);
    let t = textes(&app);
    assert_eq!(t.len(), 1);
    assert!(t[0].starts_with("**Le titre**"), "{t:?}");
    assert!(app.store.active_board().expect("").images.is_empty());
}

/// **Hors ligne, le lien reste, et le message dit pourquoi, et que l'image se redemandera** (🐞 545) — aucun geste de plus.
#[test]
fn page_202_sans_reseau_le_lien_reste_et_le_dit() {
    let mut app = app();
    app.depot.relances.recherche_de_page = muette;
    coller(&mut app, ADRESSE);
    let gestes = app.store.undo_depth();
    attendre(&mut app);
    assert_eq!(textes(&app), [format!("[{ADRESSE}]({ADRESSE})")]);
    assert_eq!(app.store.undo_depth(), gestes, "aucun geste");
    let message = app.ui.toast_message().expect("un message").to_string();
    assert!(message.contains("la redemandera"), "{message}");
    assert!(message.contains("délai dépassé"), "{message}");
}

/// **Une phrase qui contient une adresse reste un texte** : ce sont ses mots — l'adresse
/// devant ou derrière.
#[test]
fn page_202_une_phrase_avec_une_adresse_reste_un_texte() {
    for phrase in [format!("à lire : {ADRESSE}"), format!("{ADRESSE} à lire")] {
        let mut app = app();
        app.depot.relances.recherche_de_page = avec_image;
        coller(&mut app, &phrase);
        assert!(app.depot.en_chemin.is_empty(), "rien ne se cherche");
        assert_eq!(textes(&app), [phrase]);
    }
}

/// **Collé dans une membrane, la page y reste** : elle grandit pour la contenir.
#[test]
fn page_202_dans_une_membrane_la_page_y_reste() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let m = Annotation::membrane("m-1", 0.0, 0.0, 400.0, 300.0);
    app.store.add_annotation(&board, m);
    app.depot.relances.recherche_de_page = avec_image;
    coller(&mut app, ADRESSE);
    attendre(&mut app);
    let b = app.store.active_board().expect("un tableau");
    assert_eq!(b.images[0].membrane_id.as_deref(), Some("m-1"));
    let legende = (b.annotations.iter())
        .find(|a| matches!(a, Annotation::Text { .. }))
        .expect("la légende");
    assert_eq!(legende.membrane_id(), Some("m-1"));
    let (membrane, boite) = (
        b.annotations
            .iter()
            .find(|a| a.id() == "m-1")
            .and_then(Annotation::rect),
        legende.rect(),
    );
    let (membrane, boite) = (membrane.expect("la membrane"), boite.expect("sa boîte"));
    assert!(membrane.bottom() >= boite.bottom(), "la membrane a grandi");
}
