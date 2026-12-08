//! La sonde de la scène (fiche 281) : le cadre qui change dit tout ; un nœud changé, choisi,
//! retiré, ou une flèche dont un bout est choisi, salissent leur seule place.

use super::{SondeDeLaScene, Vue};
use crate::app::GlucoseApp;
use crate::params::SceneOverlay;
use crate::renderer::Regard;
use crate::salissure::Salissure;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, Viewport};

const FENETRE: (u32, u32) = (1440, 900);

/// Deux textes et une flèche de l'un à l'autre ; la vue sans décalage ni zoom, rien de choisi.
fn application() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.viewport = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
    }
    app.store
        .add_annotation(&board, Annotation::text("a", 100.0, 300.0, "un"));
    app.store
        .add_annotation(&board, Annotation::text("b", 900.0, 300.0, "deux"));
    let mut fleche = Annotation::arrow("f", 200.0, 320.0, 900.0, 320.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut fleche
    {
        *source_id = Some("a".into());
        *target_id = Some("b".into());
    }
    app.store.add_annotation(&board, fleche);
    app.store.clear_selection();
    app
}

/// Ce que la sonde dit de cette image.
fn sonder(app: &mut GlucoseApp, sonde: &mut SondeDeLaScene) -> Salissure {
    let guides = app.active_guides.clone();
    let overlay = SceneOverlay::sans_rien(&guides);
    let vue = Vue::de((&app.store, &app.ui, &overlay), FENETRE, Regard::immobile());
    sonde.comparer(&mut app.renderer, vue)
}

/// La sonde a vu l'image telle qu'elle est : la suivante, sans geste, ne salit rien.
fn sonde_au_repos(app: &mut GlucoseApp) -> SondeDeLaScene {
    let mut sonde = SondeDeLaScene::default();
    assert_eq!(
        sonder(app, &mut sonde),
        Salissure::Tout,
        "la première image n'a rien à qui se comparer"
    );
    assert_eq!(sonder(app, &mut sonde), Salissure::Rien, "rien n'a changé");
    sonde
}

fn zones(s: Salissure) -> Vec<Rect> {
    match s {
        Salissure::Zones(z) => z,
        autre => panic!("des zones attendues : {autre:?}"),
    }
}

/// Une zone passe-t-elle à moins de 8 unités de `(x, y)` ? Le tracé d'une flèche droite n'a
/// pas d'épaisseur (son encre est un trait), et son routage le décale de quelques unités.
fn couvre(zones: &[Rect], (x, y): (f64, f64)) -> bool {
    let pres = |z: &&Rect| {
        let dx = (z.left - x).max(x - (z.left + z.width)).max(0.0);
        let dy = (z.top - y).max(y - (z.top + z.height)).max(0.0);
        dx.max(dy) < 8.0
    };
    zones.iter().any(|z| pres(&z))
}

#[test]
fn le_cadre_qui_change_repeint_tout() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    let board = app.store.project.active_board_id.clone();
    let vp = Viewport {
        x: 40.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vp);
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Tout);
    assert_eq!(sonder(&mut app, &mut sonde), Salissure::Rien);
}

#[test]
fn un_texte_change_salit_sa_seule_place() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    if let Some(b) = app.store.active_board_mut() {
        for a in &mut b.annotations {
            if let Annotation::Text { id, text, .. } = a {
                if id == "b" {
                    *text = "deux, récrit".into();
                }
            }
        }
    }
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&z, (905.0, 305.0)), "le texte récrit : {z:?}");
    assert!(
        !couvre(&z, (105.0, 305.0)),
        "l'autre texte n'a pas changé : {z:?}"
    );
}

#[test]
fn choisir_un_texte_allume_sa_fleche() {
    // Le texte choisi change d'allure, et la flèche dont il est un bout s'allume (en_lumiere) :
    // les deux salissent leur place — l'autre texte, non.
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    app.store.select_annotation("a".into(), false);
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&z, (105.0, 305.0)), "le texte choisi : {z:?}");
    assert!(
        couvre(&z, (550.0, 320.0)),
        "la flèche dont un bout est choisi : {z:?}"
    );
    assert!(
        !couvre(&z, (1000.0, 320.0)),
        "l'autre bout n'a pas changé : {z:?}"
    );
}

#[test]
fn un_texte_retire_salit_sa_place_d_avant() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    let board = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&board, &["b"]);
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(
        couvre(&z, (905.0, 305.0)),
        "la place du texte retiré : {z:?}"
    );
}

#[test]
fn le_rectangle_elastique_salit_sa_place() {
    let mut app = application();
    let mut sonde = sonde_au_repos(&mut app);
    let guides = app.active_guides.clone();
    let overlay = SceneOverlay {
        selection_box: Some((400.0, 500.0, 600.0, 700.0)),
        ..SceneOverlay::sans_rien(&guides)
    };
    let vue = Vue::de((&app.store, &app.ui, &overlay), FENETRE, Regard::immobile());
    let z = zones(sonde.comparer(&mut app.renderer, vue));
    assert!(couvre(&z, (500.0, 600.0)), "le rectangle tracé : {z:?}");
    // Le rectangle lâché disparaît : sa place d'avant se salit.
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(couvre(&z, (500.0, 600.0)), "le rectangle lâché : {z:?}");
}

/// **TITRE-1 — une membrane qui bouge salit aussi son nom**, posé au-dessus de son bord : la
/// place d'un nœud est son encre, pas sa boîte (fiche 281 ; l'épreuve du glisser d'avant la
/// fiche 281 lisait la salissure que le glisser déclarait).
#[test]
fn titre_1_une_membrane_qui_bouge_salit_son_titre() {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    let mut m = Annotation::membrane("M", 300.0, 500.0, 600.0, 300.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some("Eau".to_string());
    }
    app.store.add_annotation(&board, m);
    let haut_du_titre = 500.0 - glucose_core::membrane_titre::elevation(600.0, 300.0);
    assert!(
        haut_du_titre < 495.0,
        "le titre dépasse le bord : {haut_du_titre}"
    );
    let mut sonde = sonde_au_repos(&mut app);
    app.store.select_annotation("M".into(), false);
    let _ = sonder(&mut app, &mut sonde);
    app.store.glisser_la_selection(&board, (10.0, 0.0));
    let z = zones(sonder(&mut app, &mut sonde));
    assert!(
        z.iter().any(|z| z.top <= haut_du_titre + 1e-9),
        "le titre est sali : {z:?}"
    );
}
