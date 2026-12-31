//! **L'empreinte de vraies vues d'un document**, par les deux voies : deux états du code qui rendent les mêmes pixels rendent la même
//! liste. Usage : `empreintes_des_vues <copie.glucose>`.

use glucose_core::hash::{hex_of, sha256};
use glucose_core::persist::histoire;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, Viewport};
use glucose_desktop::bench;
use glucose_desktop::params::{Pointer, SceneOverlay};
use glucose_desktop::present::banc_gpu;
use glucose_desktop::renderer::{Regard, Renderer};
use glucose_desktop::ui::{neuve::Neuve, UiState};
use tiny_skia::Pixmap;

type Vue = (f64, f64, f64, &'static str);

const VUES: [Vue; 6] = [
    (-8987.318, 8534.779, 1.0, "text-plqn-8049"),
    (-8987.318, 8534.779, 0.3, "-"),
    (-8300.0, -5900.0, 0.6, "-"),
    (-8300.0, -5900.0, 0.2, "-"),
    (-8300.0, -5900.0, 0.05, "-"),
    (6200.0, 1650.0, 1.7, "-"),
];
const ECRANS: [(u32, u32, f32); 2] = [(1440, 900, 1.0), (1080, 2400, 2.75)];

fn main() {
    let chemin = std::env::args().nth(1).expect("une copie");
    let f = std::fs::File::open(chemin).expect("la copie");
    let ouvert = histoire::ouvrir(&mut std::io::BufReader::new(&f)).expect("un document");
    let mut projet = ouvert.projet;
    let annotations = projet
        .boards
        .iter_mut()
        .flat_map(|b| b.annotations.iter_mut());
    for (rang, a) in annotations.enumerate() {
        if let Annotation::Text { color, .. } = a {
            let teintes = [
                None,
                Some("#ff0d4b"),
                Some("#9d4bff"),
                Some("#00e39e"),
                None,
            ];
            *color = teintes[rang % teintes.len()].map(str::to_owned);
        }
    }
    let mut store = Store::new("");
    store.load_project(projet);
    let actif = store.project.active_board_id.clone();
    let mut lignes = 0;
    for (largeur, hauteur, densite) in ECRANS {
        for (x, y, scale, choisi) in VUES {
            for (nu, neuve) in [(false, false), (true, false), (false, true)] {
                let vp = Viewport {
                    x: f64::from(largeur) / 2.0 - x * scale,
                    y: f64::from(hauteur) / 2.0 - y * scale,
                    scale,
                };
                store.set_viewport(&actif, vp);
                store.selected_annotation_ids.clear();
                if choisi != "-" {
                    store.selected_annotation_ids.push(choisi.to_owned());
                }
                let mut renderer = Renderer::new();
                renderer.theme.texte_nu = nu;
                let mut ui = UiState::new();
                ui.scale_factor = densite;
                ui.neuve = neuve.then(Neuve::default);
                let taille = (largeur, hauteur);
                // Le processeur attend ses photos ; la carte graphique les trouve ensuite décodées.
                let seul = bench::render_frame(&mut renderer, &mut ui, &store, largeur, hauteur);
                let carte = par_la_carte((&mut renderer, &mut ui), &store, taille);
                println!(
                    "{largeur} {x} {y} {scale} nu={nu} neuve={neuve} {} {}",
                    &hex_of(&sha256(seul.data()))[..16],
                    &hex_of(&sha256(carte.data()))[..16],
                );
                lignes += 1;
            }
        }
    }
    println!("{lignes} vues");
}

fn par_la_carte(
    (renderer, ui): (&mut Renderer, &mut UiState),
    store: &Store,
    (l, h): (u32, u32),
) -> Pixmap {
    let guides = Default::default();
    let mut image = || {
        let neuf = || Pixmap::new(l, h).expect("un pixmap");
        let (mut dessous, mut dessus) = (neuf(), neuf());
        let confie = renderer.rendre_les_couches(
            &mut dessous.as_mut(),
            &mut dessus.as_mut(),
            store,
            (ui, Pointer { x: -1.0, y: -1.0 }),
            SceneOverlay::sans_rien(&guides),
            Regard::immobile(),
        );
        (confie, dessous, dessus)
    };
    image();
    let (confie, dessous, dessus) = image();
    let (peripherique, file) = banc_gpu::carte().expect("une carte graphique");
    let source = |cle: &_| confie.pixels(renderer, cle);
    banc_gpu::composer_les_cinq_temps(
        (&peripherique, &file),
        (l, h),
        &confie,
        (&dessous, &dessus),
        &source,
    )
    .expect("une image")
}
