//! **Ce qu'une frappe coûte dans un long texte** (🐞 185) : la mise en page et la peinture,
//! chacune à part.
//!
//! ```text
//! cargo run --release -p glucose-desktop --example bench_frappe [signes]
//! ```
//!
//! La fiche 414 a mesuré la carte entière : 5 000 signes, 7,8 ms en médiane par frappe au
//! téléphone virtuel. Ce banc dit **où** ce temps part : chaque frappe ajoute une lettre au
//! texte d'une carte, puis on chronomètre la mise en page seule (`card_text_layout`, en mode
//! source, celui de la saisie), puis l'image entière (`rendre_les_couches`, qui refait la mise
//! en page parce que la clé a changé), puis la peinture de la texture de la carte
//! (`Composant::rendre`, la mise en page alors retenue).

use glucose_core::store::Store;
use glucose_core::types::Viewport;
use glucose_desktop::interactions::tools::text_card;
use glucose_desktop::params::{Pointer, SceneOverlay};
use glucose_desktop::renderer::card::card_text_layout;
use glucose_desktop::renderer::richtext::TextMode;
use glucose_desktop::renderer::{Regard, Renderer};
use glucose_desktop::ui::UiState;
use std::time::Instant;
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (1080, 2400);
const FRAPPES: usize = 60;
const LARGEUR: f32 = 420.0;

fn texte(signes: usize) -> String {
    let phrase =
        "Une phrase ordinaire, avec **du gras** et un peu de *penché*, qui revient à la ligne. ";
    let mut t = String::new();
    while t.chars().count() < signes {
        t.push_str(phrase);
        if t.chars().count() % 700 < phrase.len() {
            t.push_str("\n\n");
        }
    }
    t
}

fn centiles(mut v: Vec<f64>) -> String {
    v.sort_by(f64::total_cmp);
    let c = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
    format!(
        "médiane {:6.2} ms   p90 {:6.2}   pire {:6.2}",
        c(0.5),
        c(0.9),
        c(1.0)
    )
}

fn main() {
    let signes: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(5_000);
    let mut renderer = Renderer::new();
    for echelle in [1.0f64, 1.6] {
        let mut store = Store::new("frappe");
        let board = store.project.active_board_id.clone();
        let mut corps = texte(signes);
        let carte = text_card(
            &renderer.typography,
            &renderer.math,
            "long",
            0.0,
            0.0,
            corps.clone(),
        );
        store.add_annotation(&board, carte);
        store.clear_selection();
        store.set_viewport(
            &board,
            Viewport {
                x: 10.0,
                y: 10.0,
                scale: echelle,
            },
        );
        let mut dessous = Pixmap::new(ECRAN.0, ECRAN.1).expect("un pixmap");
        let mut dessus = Pixmap::new(ECRAN.0, ECRAN.1).expect("un pixmap");
        let mut ui = UiState::new();
        let guides = glucose_core::smart_align::SnapGuides::default();
        let (mut mise_en_page, mut image, mut peinture) = (Vec::new(), Vec::new(), Vec::new());
        let mut pixels = (0, 0);
        for i in 0..FRAPPES {
            corps.push(if i % 6 == 5 { ' ' } else { 'a' });
            store.ecrire_le_texte(&board, "long", &corps);

            let t = Instant::now();
            let l = card_text_layout(
                &renderer.typography,
                &renderer.math,
                &corps,
                LARGEUR,
                TextMode::Source,
            );
            mise_en_page.push(t.elapsed().as_secs_f64() * 1000.0);
            std::hint::black_box(l);

            let t = Instant::now();
            let confie = renderer.rendre_les_couches(
                &mut dessous.as_mut(),
                &mut dessus.as_mut(),
                &store,
                (&mut ui, Pointer { x: 0.0, y: 0.0 }),
                SceneOverlay::sans_rien(&guides),
                Regard {
                    degradation_permise: false,
                    en_mouvement: false,
                    repos: None,
                },
            );
            image.push(t.elapsed().as_secs_f64() * 1000.0);

            let t = Instant::now();
            for tex in confie.textures() {
                if let Some(c) = confie.composant(&tex.cle) {
                    if let Some(p) = c.rendre(renderer.kit()) {
                        pixels = (p.width(), p.height());
                    }
                }
            }
            peinture.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        println!(
            "{signes} signes, échelle {echelle}, texture {} × {} px",
            pixels.0, pixels.1
        );
        println!("  mise en page seule      {}", centiles(mise_en_page));
        println!("  image (rendre_les_couches) {}", centiles(image));
        println!("  peinture des textures   {}", centiles(peinture));
    }
}
