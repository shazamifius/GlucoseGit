//! **Ce que coûte une carte qui porte un long script** : la limite de 100 000 octets d'un fichier
//! déposé (`INLINE_MAX_BYTES`) se juge sur ces chiffres. La frappe, elle, se mesure par
//! `bench_frappe <signes> script`.
//!
//! ```text
//! cargo run --profile essai -p glucose-desktop --example bench_long_script [octets…]
//! ```
//!
//! Pour chaque taille : le poids du document, celui d'**une lettre validée** (le geste écrit dans
//! l'histoire du fichier), la relecture du document, et la première image à trois distances.

use glucose_core::persist::histoire::{self, Geste};
use glucose_core::store::Store;
use glucose_core::types::Viewport;
use glucose_desktop::interactions::tools::text_card;
use glucose_desktop::params::{Pointer, SceneOverlay};
use glucose_desktop::renderer::{Regard, Renderer};
use glucose_desktop::ui::UiState;
use std::time::Instant;
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (1920, 1080);

/// Un script de Maya d'au moins `octets` octets, dont aucune ligne ne ressemble à une autre.
fn script(octets: usize) -> String {
    let mut code = String::with_capacity(octets + 100);
    let mut k = 0;
    while code.len() < octets {
        code.push_str(&format!(
            "def range_{k}(noms, pas={k}.5):\n    # le joint numéro {k}\n    for nom in noms:\n        \
             cmds.setAttr(nom + '.radius', pas * {k})\n    return None\n\n"
        ));
        k += 1;
    }
    glucose_core::file_kind::as_markdown("joints.py", &code, false)
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

/// La médiane de cinq mesures.
fn mediane(mut faire: impl FnMut() -> f64) -> f64 {
    let mut v: Vec<f64> = (0..5).map(|_| faire()).collect();
    v.sort_by(f64::total_cmp);
    v[2]
}

fn main() {
    let tailles: Vec<usize> = (std::env::args().skip(1))
        .filter_map(|a| a.parse().ok())
        .collect();
    let tailles = if tailles.is_empty() {
        vec![10_000, 100_000, 1_000_000, 5_000_000]
    } else {
        tailles
    };
    for octets in tailles {
        mesurer(octets);
    }
}

fn mesurer(octets: usize) {
    let corps = script(octets);
    let mut renderer = Renderer::new();
    let mut store = Store::new("long");
    let board = store.project.active_board_id.clone();
    let t = Instant::now();
    let carte = text_card(
        &renderer.typography,
        &renderer.math,
        "long",
        0.0,
        0.0,
        corps.clone(),
    );
    let deposer = ms(t);
    store.add_annotation(&board, carte);
    store.clear_selection();
    let _ = store.journal.prendre_les_ecrits();
    let base = histoire::contenu_instantane(&store.project);
    println!(
        "── {} octets, {} lignes",
        corps.len(),
        corps.lines().count()
    );
    println!("   dépôt (la carte mesurée)     {deposer:9.2} ms");
    println!("   document                     {:9} octets", base.len());
    let relire = mediane(|| {
        let t = Instant::now();
        std::hint::black_box(histoire::lire_instantane(&base).expect("relu"));
        ms(t)
    });
    println!("   document relu                {relire:9.2} ms");
    une_lettre(&mut store, &board, &corps);
    for (echelle, dit) in [(1.0, "de près"), (0.3, "de loin"), (0.02, "de très loin")] {
        store.set_viewport(
            &board,
            Viewport {
                x: 10.0,
                y: 10.0,
                scale: echelle,
            },
        );
        renderer = Renderer::new();
        let premiere = image(&mut renderer, &store);
        let suivante = mediane(|| image(&mut renderer, &store));
        println!("   image {dit:13}  première {premiere:9.2} ms   suivante {suivante:7.2} ms");
    }
}

/// Une lettre écrite au milieu, puis validée : ce que l'histoire du fichier en garde.
fn une_lettre(store: &mut Store, board: &str, corps: &str) {
    let milieu = (corps.len() / 2..)
        .find(|&k| corps.is_char_boundary(k))
        .expect("une lettre");
    let mut neuf = corps.to_string();
    neuf.insert(milieu, 'a');
    let t = Instant::now();
    store.ecrire_le_texte(board, "long", &neuf);
    let valider = ms(t);
    let t = Instant::now();
    let poids: usize = (store.journal.prendre_les_ecrits().into_iter())
        .map(|transaction| {
            histoire::contenu_geste(&Geste {
                instant: 0,
                auteur: 1,
                transaction,
            })
            .len()
        })
        .sum();
    println!(
        "   une lettre validée           {poids:9} octets de plus, {valider:.2} ms puis {:.2} ms à écrire",
        ms(t)
    );
}

/// Une image entière, textures comprises, en millisecondes.
fn image(renderer: &mut Renderer, store: &Store) -> f64 {
    let mut dessous = Pixmap::new(ECRAN.0, ECRAN.1).expect("un pixmap");
    let mut dessus = Pixmap::new(ECRAN.0, ECRAN.1).expect("un pixmap");
    let guides = glucose_core::smart_align::SnapGuides::default();
    let mut ui = UiState::new();
    let t = Instant::now();
    let confie = renderer.rendre_les_couches(
        &mut dessous.as_mut(),
        &mut dessus.as_mut(),
        store,
        (&mut ui, Pointer { x: 0.0, y: 0.0 }),
        SceneOverlay::sans_rien(&guides),
        Regard {
            degradation_permise: false,
            en_mouvement: false,
            repos: None,
        },
    );
    for tex in confie.textures() {
        if confie.composant(&tex.cle).is_some() {
            std::hint::black_box(confie.pixels(renderer, &tex.cle).is_some());
        }
    }
    ms(t)
}
