//! **Les textes que personne n'écrit, mais qu'on colle** (fiche 732, § 3) : dix mille formules sur une ligne, un tableau de mille
//! colonnes, une liste de cent niveaux, dix millions de signes. Chaque scène dit ce que coûtent sa pose, sa lecture, une image, et
//! une lettre tapée au bout.
//!
//! ```text
//! cargo run --profile essai -p glucose-desktop --example bench_extremes [scène]
//! ```

use glucose_core::store::Store;
use glucose_core::types::{Annotation, Viewport};
use glucose_desktop::interactions::tools::text_card;
use glucose_desktop::params::{Pointer, SceneOverlay};
use glucose_desktop::renderer::card::card_text_layout;
use glucose_desktop::renderer::richtext::TextMode;
use glucose_desktop::renderer::{Regard, Renderer, TextEditSession};
use glucose_desktop::ui::UiState;
use std::time::Instant;
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (1920, 1080);

fn colonnes(n: usize) -> String {
    let ligne = |mot: &dyn Fn(usize) -> String| {
        let cases: Vec<String> = (0..n).map(mot).collect();
        format!("| {} |\n", cases.join(" | "))
    };
    [
        ligne(&|i| format!("c{i}")),
        ligne(&|_| "---".into()),
        ligne(&|i| i.to_string()),
    ]
    .concat()
}

fn niveaux(n: usize) -> String {
    (0..n)
        .map(|i| format!("{}- niveau {i}\n", "  ".repeat(i)))
        .collect()
}

fn phrases(signes: usize) -> String {
    let phrase = "Une phrase ordinaire, collée d'un livre, qui revient à la ligne. ";
    let paragraphe = format!("{}\n\n", phrase.repeat(10));
    paragraphe.repeat(signes.div_ceil(paragraphe.chars().count()))
}

fn scenes() -> Vec<(&'static str, String)> {
    vec![
        ("formules-1000", "$a$ ".repeat(1_000)),
        ("formules-2000", "$a$ ".repeat(2_000)),
        ("formules-10000", "$a$ ".repeat(10_000)),
        ("colonnes-80", colonnes(80)),
        ("colonnes-1000", colonnes(1_000)),
        ("niveaux-41", niveaux(41)),
        ("niveaux-100", niveaux(100)),
        ("ligne-100000", "mot ".repeat(25_000)),
        ("signes-1000000", phrases(1_000_000)),
        ("signes-10000000", phrases(10_000_000)),
    ]
}

/// Le temps d'un geste, en millisecondes.
fn temps<T>(geste: impl FnOnce() -> T) -> (f64, T) {
    let t = Instant::now();
    let rendu = geste();
    (t.elapsed().as_secs_f64() * 1000.0, rendu)
}

/// Une image entière, texture de la carte comprise.
fn image(
    renderer: &mut Renderer,
    store: &Store,
    (saisie, montrer): (Option<&TextEditSession>, Option<std::path::PathBuf>),
) -> f64 {
    let mut dessous = Pixmap::new(ECRAN.0, ECRAN.1).expect("un pixmap");
    let mut dessus = Pixmap::new(ECRAN.0, ECRAN.1).expect("un pixmap");
    let mut ui = UiState::new();
    let guides = glucose_core::smart_align::SnapGuides::default();
    temps(|| {
        let confie = renderer.rendre_les_couches(
            &mut dessous.as_mut(),
            &mut dessus.as_mut(),
            store,
            (&mut ui, Pointer { x: 0.0, y: 0.0 }),
            SceneOverlay {
                editing: saisie,
                ..SceneOverlay::sans_rien(&guides)
            },
            Regard {
                degradation_permise: false,
                en_mouvement: false,
                repos: None,
            },
        );
        for tex in confie.textures() {
            if confie.composant(&tex.cle).is_some() {
                let pixels = confie.pixels(renderer, &tex.cle);
                if let (Some(p), Some(ou)) = (pixels, &montrer) {
                    p.vue().to_owned().save_png(ou).expect("une image");
                }
            }
        }
    })
    .0
}

fn mesurer(nom: &str, corps: String) {
    let mut renderer = Renderer::new();
    let mut store = Store::new("extremes");
    let board = store.project.active_board_id.clone();
    let signes = corps.chars().count();
    let (pose, carte) = temps(|| {
        text_card(
            &renderer.typography,
            &renderer.math,
            "x",
            0.0,
            0.0,
            corps.clone(),
        )
    });
    let large = match &carte {
        Annotation::Text { width: Some(l), .. } => *l as f32,
        _ => 600.0,
    };
    let (entree, ()) = temps(|| {
        store.add_annotation(&board, carte);
    });
    store.clear_selection();
    let vue = Viewport {
        x: 10.0,
        y: 10.0,
        scale: 1.0,
    };
    store.set_viewport(&board, vue);
    let (lecture, plan) = temps(|| {
        let kit = (&renderer.typography, &renderer.math);
        card_text_layout(kit.0, kit.1, &corps, large, TextMode::Rendered)
    });
    drop(plan);
    let premiere = image(&mut renderer, &store, (None, None));
    let suivante = image(&mut renderer, &store, (None, None));
    if let Some(d) = std::env::var_os("GLUCOSE_IMAGES") {
        let ou = std::path::PathBuf::from(d).join(format!("{nom}.png"));
        image(&mut renderer, &store, (None, Some(ou)));
    }
    let mut ecrit = corps;
    let mut frappes = Vec::new();
    for _ in 0..3 {
        ecrit.push('a');
        let saisie = TextEditSession {
            ann_id: "x".into(),
            selection: glucose_core::text::Selection::at(ecrit.len()),
            buffer: ecrit.clone(),
            goal_x: None,
            blink_timer: Instant::now(),
            curseur_visible: true,
        };
        frappes.push(image(&mut renderer, &store, (Some(&saisie), None)));
    }
    println!(
        "{nom:16} {signes:9} signes, large {large:6.0} | pose {pose:9.1} ms, entrée {entree:7.1}, lecture {lecture:9.1} | \
         1re image {premiere:9.1}, suivante {suivante:7.1} | lettres {:9.1} {:9.1} {:9.1}",
        frappes[0], frappes[1], frappes[2]
    );
}

fn main() {
    let demande = std::env::args().nth(1);
    for (nom, corps) in scenes() {
        if demande.as_deref().is_none_or(|d| nom.starts_with(d)) {
            mesurer(nom, corps);
        }
    }
}
