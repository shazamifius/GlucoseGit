//! **Ce que coûte un index rangé aux boîtes montrées** (🐞 215) : la hauteur que demande chaque
//! texte du tableau, mesurée la première fois puis relue, à côté de l'indexation elle-même.
//!
//! ```text
//! cargo run --release -p glucose-desktop --example bench_index_montre -- <copie.glucose>
//! cargo run --release -p glucose-desktop --example bench_index_montre -- 10000 300
//! ```

use glucose_core::quadtree::SpatialHash;
use glucose_core::store::pousser::{hauteur_montree, murs_du_tableau};
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Board, Project, Viewport};
use glucose_desktop::renderer::Renderer;
use glucose_desktop::ui::UiState;
use std::time::Instant;
use tiny_skia::Pixmap;

const PASSES: usize = 200;

/// La médiane et le p99 de `PASSES` tours, en microsecondes.
fn mesurer(mut tour: impl FnMut()) -> (f64, f64) {
    let mut t: Vec<f64> = (0..PASSES)
        .map(|_| {
            let debut = Instant::now();
            tour();
            debut.elapsed().as_secs_f64() * 1e6
        })
        .collect();
    t.sort_by(f64::total_cmp);
    (t[PASSES / 2], t[PASSES * 99 / 100])
}

/// `n` textes de `signes` caractères, en colonnes, à la hauteur d'une seule ligne.
fn fabrique(n: usize, signes: usize) -> Project {
    let mut projet = Project::new("banc");
    for k in 0..n {
        let (x, y) = ((k % 100) as f64 * 700.0, (k / 100) as f64 * 600.0);
        let texte: String = (0..signes / 6)
            .map(|m| format!("mot{:02} ", (k + m) % 100))
            .collect();
        let nom = format!("t-{k}");
        projet.boards[0]
            .annotations
            .push(Annotation::text(nom, x, y, texte));
    }
    projet
}

fn un_tableau(renderer: &Renderer, b: &Board) {
    let textes: Vec<(&Annotation, &str, glucose_core::geometry::Rect)> = (b.annotations.iter())
        .filter_map(|a| match a {
            Annotation::Text { text, .. } => Some((a, text.as_str(), a.rect()?)),
            _ => None,
        })
        .collect();
    if textes.is_empty() {
        return;
    }
    let murs = murs_du_tableau(b);
    let polices = (&renderer.typography, &renderer.math);
    let besoins = || -> Vec<f64> {
        (textes.iter())
            .map(|(a, t, r)| renderer.mises_en_page.besoin(polices, a.id(), t, r.width))
            .collect()
    };
    let debut = Instant::now();
    let b1 = besoins();
    let premiere = debut.elapsed().as_secs_f64() * 1e3;
    let relire = mesurer(|| drop(std::hint::black_box(besoins())));
    let mut index = SpatialHash::new(1000.0);
    index.index_board(b);
    let indexer = mesurer(|| index.index_board(b));
    let mut depassent: Vec<f64> = (textes.iter().zip(&b1))
        .map(|((_, _, r), besoin)| hauteur_montree(*r, *besoin, &murs) - r.height)
        .filter(|d| *d != 0.0)
        .collect();
    depassent.sort_by(f64::total_cmp);
    let octets: usize = textes.iter().map(|t| t.1.len()).sum();
    println!(
        "{} : {} textes, {} Kio ; première mesure {premiere:.1} ms ; relire {:.0} µs (p99 {:.0}) ; \
         indexer {:.0} µs (p99 {:.0}) ; {} dépassent, médiane {:.0}, max {:.0}",
        b.id, textes.len(), octets / 1024, relire.0, relire.1, indexer.0, indexer.1,
        depassent.len(),
        depassent.get(depassent.len() / 2).unwrap_or(&0.0),
        depassent.last().unwrap_or(&0.0),
    );
}

/// **Ce que l'application en paie** : ranger l'index après un changement du document, et une image
/// pendant un défilement — le même fichier se compile sur le code d'avant, pour comparer les deux.
fn dans_l_application(mut store: Store) {
    let mut renderer = Renderer::new();
    let mut ui = UiState::new();
    let tableau = store.project.active_board_id.clone();
    let vue = |x: f64, y: f64| Viewport { x, y, scale: 0.4 };
    store.set_viewport(&tableau, vue(0.0, 0.0));
    if let Some(b) = store.active_board() {
        for a in &b.annotations {
            if let (Annotation::Text { text, .. }, Some(r)) = (a, a.rect()) {
                let polices = (&renderer.typography, &renderer.math);
                renderer
                    .mises_en_page
                    .besoin(polices, a.id(), text, r.width);
            }
        }
    }
    let ranger = mesurer(|| {
        store.bump_version();
        renderer.sync_spatial_index(&store);
    });
    let mut pixmap = Pixmap::new(1280, 800).expect("une image");
    let mut k = 0.0;
    let defiler = mesurer(|| {
        k += 1.0;
        store.set_viewport(&tableau, vue(-k * 7.0, -k * 11.0));
        glucose_desktop::bench::render_into(&mut renderer, &mut ui, &store, &mut pixmap);
    });
    // Un glisser, comme la main le fait : un seul geste ouvert, un pas et une image à la fois.
    store.set_viewport(&tableau, vue(0.0, 0.0));
    let premier = store
        .active_board()
        .and_then(|b| {
            b.annotations
                .iter()
                .find(|a| matches!(a, Annotation::Text { .. }))
        })
        .map(|a| a.id().to_string());
    if let Some(id) = premier {
        store.select_annotation(id, false);
    }
    let version = store.version;
    store.begin_live_edit();
    let mut pas = 0.0;
    let glisser = mesurer(|| {
        pas += 1.0;
        store.glisser_la_selection(&tableau, (pas, pas));
        glucose_desktop::bench::render_into(&mut renderer, &mut ui, &store, &mut pixmap);
    });
    let versions = store.version - version;
    store.end_live_edit();
    println!(
        "une image qui glisse un texte : {:.2} ms (p99 {:.2}) ; {versions} version(s) pour {PASSES} images",
        glisser.0 / 1e3, glisser.1 / 1e3
    );
    println!(
        "ranger l'index : {:.0} µs (p99 {:.0}) ; une image qui défile : {:.2} ms (p99 {:.2})",
        ranger.0,
        ranger.1,
        defiler.0 / 1e3,
        defiler.1 / 1e3
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let nombre = |k: usize, d: usize| args.get(k).and_then(|a| a.parse().ok()).unwrap_or(d);
    let projet = match args.first() {
        Some(chemin) if chemin.parse::<usize>().is_err() => {
            let f = std::fs::File::open(chemin).expect("la copie");
            let o = glucose_core::persist::histoire::ouvrir(&mut std::io::BufReader::new(f));
            o.expect("un document").projet
        }
        _ => fabrique(nombre(0, 10_000), nombre(1, 300)),
    };
    let renderer = Renderer::new();
    for b in &projet.boards {
        un_tableau(&renderer, b);
    }
    let mut store = Store::new("banc");
    store.load_project(projet);
    dans_l_application(store);
}
