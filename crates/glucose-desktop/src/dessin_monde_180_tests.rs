//! **🐞 180 — le monde entier se dessine sous toute vue** (fiche 410). Trouvé par le fuzz du
//! dessin (fiche 409, tour 6, graine 233132294) : un post-it démesuré, ramené à la taille du monde
//! (fiche 409 § 3), vu au zoom le plus fort près du bord du monde, mesurait 2³² pixels à l'écran ;
//! tiny-skia décale en `i32` le haut et le bas de ce qu'il remplit (`bounds.top() << 2`) et
//! écrivait hors de son tampon : Glucose paniquait.
//!
//! L'épreuve ne tire rien au hasard : chaque sorte de nœud, aussi grande que le monde, choisie
//! (son anneau, ses poignées), sous la vue la plus forte et la plus faible, à chaque coin du monde,
//! au milieu de chaque bord et au centre — l'image se dessine.

use crate::app::GlucoseApp;
use crate::params::{Pointer, SceneOverlay};
use crate::persist::adopter::Memoire;
use glucose_core::monde::{MONDE, TAILLE_MAX};
use glucose_core::types::{
    Annotation, BoardImage, BoardZone, CanvasFolder, Project, StickyOperator, Viewport,
};
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (640, 400);

/// Un tableau où chaque sorte de nœud couvre le monde d'un bord à l'autre.
fn le_monde_plein() -> Project {
    let (o, t) = (-MONDE, TAILLE_MAX);
    let mut projet = Project::new("monde");
    let mut texte = Annotation::text("texte", o, o, "Un texte grand comme le monde");
    if let Annotation::Text { width, height, .. } = &mut texte {
        (*width, *height) = (Some(t), Some(t));
    }
    let mut papier = Annotation::sticky("papier", o, o, "Un post-it grand comme le monde");
    let mut pilule = Annotation::sticky("pilule", o, o, "");
    for (p, op) in [
        (&mut papier, None),
        (&mut pilule, Some(StickyOperator::And)),
    ] {
        if let Annotation::Sticky {
            width,
            height,
            operator,
            ..
        } = p
        {
            (*width, *height, *operator) = (Some(t), Some(t), op);
        }
    }
    let tableau = &mut projet.boards[0];
    tableau.annotations = vec![
        Annotation::membrane("membrane", o, o, t, t),
        texte,
        papier,
        pilule,
    ];
    tableau.images = vec![BoardImage::new("photo", 0.0, 0.0, t, t)];
    let mut dossier = CanvasFolder::new("dossier", "Le monde", "ailleurs");
    (dossier.x, dossier.y, dossier.width, dossier.height) = (o, o, t, t);
    tableau.folders = vec![dossier];
    tableau.zones = vec![BoardZone::new("zone", o, o, t, t)];
    projet
}

/// La vue qui met le point `(mx, my)` du monde au milieu de l'écran, à l'échelle `z`.
fn regarder((mx, my): (f64, f64), z: f64) -> Viewport {
    Viewport {
        x: f64::from(ECRAN.0) / 2.0 - mx * z,
        y: f64::from(ECRAN.1) / 2.0 - my * z,
        scale: z,
    }
}

#[test]
fn test_180_le_monde_entier_se_dessine_sous_toute_vue() {
    let mut app = GlucoseApp::new();
    app.adopter_le_projet(le_monde_plein(), Memoire::default());
    for id in ["membrane", "texte", "papier", "pilule"] {
        app.store.selected_annotation_ids.push(id.into());
    }
    app.store.selected_image_ids.push("photo".into());
    app.store.selected_folder_ids.push("dossier".into());
    let tableau = app.store.project.active_board_id.clone();
    let mut pixmap = Pixmap::new(ECRAN.0, ECRAN.1).expect("pixmap");
    let bords = [-MONDE, 0.0, MONDE];
    for z in [Viewport::MAX_SCALE, Viewport::MIN_SCALE] {
        for &mx in &bords {
            for &my in &bords {
                println!("vue : échelle {z}, le monde en ({mx}, {my}) au milieu");
                app.store.set_viewport(&tableau, regarder((mx, my), z));
                let overlay = SceneOverlay::sans_rien(&app.active_guides);
                app.renderer.render(
                    &mut pixmap.as_mut(),
                    &app.store,
                    &mut app.ui,
                    overlay,
                    Pointer { x: 0.0, y: 0.0 },
                    crate::renderer::Regard::immobile(),
                );
            }
        }
    }
}
