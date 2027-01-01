//! **Ce que coûte la lumière de loin** (fiche 675), à côté de la lueur d'aujourd'hui qu'elle remplace : le temps que la carte
//! graphique met à éclairer une image, seule, sans rien d'autre à dessiner.
//!
//! ```text
//! cargo run --release -p glucose-desktop --example bench_lumiere [largeur hauteur densité]
//! ```
//!
//! Sans rien, un téléphone : 1080 × 2400, 2,75. `WGPU_BACKEND=gl` le joue par OpenGL.
//!
//! # Ce qu'il faut lire
//!
//! Chaque chiffre est la médiane de trente lots de vingt images, attendus jusqu'au bout, moins la même image vide. Les deux
//! façons alternent d'un lot à l'autre : une carte qui chauffe ou change de vitesse les touche pareil. **Ce qui condamnerait la
//! lumière** : plus de 1,5 ms sur la carte d'un vrai téléphone (une image en dure 10 à cent par seconde). De très loin elle
//! coûtera sans doute plus que la lueur d'aujourd'hui, qui n'y remplit qu'un tiers d'écran.

use glucose_core::store::Store;
use glucose_core::types::Viewport;
use glucose_desktop::interactions::tools::text_card;
use glucose_desktop::params::{Pointer, SceneOverlay};
use glucose_desktop::present::banc_gpu;
use glucose_desktop::present::lueurs_gpu::Lueurs;
use glucose_desktop::present::lumiere_gpu::LumiereGpu;
use glucose_desktop::renderer::{Confie, Regard, Renderer};
use glucose_desktop::ui::UiState;
use std::time::Instant;
use tiny_skia::Pixmap;

const PHRASE: &str = "Une phrase qui ressemble à ce qu'on écrit vraiment, assez longue pour courir sur deux ou trois lignes. ";
const LOTS: usize = 30;
const IMAGES: u32 = 20;

fn main() {
    let lus: Vec<f32> = std::env::args().skip(1).flat_map(|a| a.parse()).collect();
    let (l, h, densite) = match lus[..] {
        [l, h, d] => (l as u32, h as u32, d),
        _ => (1080, 2400, 2.75),
    };
    let Some(carte) = banc_gpu::carte() else {
        println!("Aucune carte graphique : rien à mesurer.");
        return;
    };
    println!("\n  {:?}", carte.0.adapter_info());
    println!("  {l} x {h}, {densite} pixels par point ; 400 textes ; en millisecondes par image\n");
    println!(
        "    {:>8} {:>10} {:>10} {:>10}",
        "echelle", "parole", "lueurs", "lumiere"
    );
    for lecture in [0.8, 0.6, 0.43, 0.2, 0.1, 0.05, 0.02] {
        let confie = confier((l, h), densite, lecture);
        let (lueurs, lumiere) = mesurer(&carte, (l, h), &confie);
        let parole = confie.lumiere.parole;
        println!("    {lecture:>8} {parole:>10.2} {lueurs:>10.3} {lumiere:>10.3}");
    }
    println!();
}

/// Un mur de 400 textes, vu à cette part de sa taille réelle, avec la lumière allumée.
fn confier((l, h): (u32, u32), densite: f32, lecture: f64) -> Confie {
    let mut renderer = Renderer::new();
    renderer.theme.texte_nu = true;
    renderer.theme.lumiere_de_loin = true;
    let mut store = Store::new("lumiere");
    let board = store.project.active_board_id.clone();
    for i in 0..400usize {
        let (x, y) = ((i % 20) as f64 * 340.0, (i / 20) as f64 * 300.0);
        let texte = PHRASE.repeat(1 + i % 4);
        let (typo, math) = (&renderer.typography, &renderer.math);
        store.add_annotation(&board, text_card(typo, math, format!("t{i}"), x, y, texte));
    }
    store.clear_selection();
    let scale = lecture * f64::from(densite);
    // Le milieu du mur au milieu de l'écran.
    let vue = Viewport {
        x: f64::from(l) / 2.0 - 3400.0 * scale,
        y: f64::from(h) / 2.0 - 3000.0 * scale,
        scale,
    };
    store.set_viewport(&board, vue);
    let mut ui = UiState::new();
    ui.scale_factor = densite;
    let guides = glucose_core::smart_align::SnapGuides::default();
    let mut confie = Confie::default();
    // Les tuiles se relèvent sous un budget de temps : assez d'images pour qu'elles soient toutes prêtes.
    for _ in 0..60 {
        let mut dessous = Pixmap::new(l, h).expect("un pixmap");
        let mut dessus = Pixmap::new(l, h).expect("un pixmap");
        confie = renderer.rendre_les_couches(
            &mut dessous.as_mut(),
            &mut dessus.as_mut(),
            &store,
            (&mut ui, Pointer { x: -1.0, y: -1.0 }),
            SceneOverlay::sans_rien(&guides),
            Regard::immobile(),
        );
    }
    confie
}

/// Les lueurs d'aujourd'hui, puis la lumière : la médiane de chacune, moins celle d'une image vide.
fn mesurer(
    (peripherique, file): &(wgpu::Device, wgpu::Queue),
    (l, h): (u32, u32),
    confie: &Confie,
) -> (f64, f64) {
    let ecran = (l as f32, h as f32);
    let mut lueurs = Lueurs::nouvelles(peripherique, banc_gpu::FORMAT);
    lueurs.preparer(peripherique, file, ecran, &confie.lueurs);
    lueurs.preparer_le_monde((peripherique, file), ecran, &confie.monde_lueurs);
    let mut lumiere = LumiereGpu::nouvelle(peripherique, banc_gpu::FORMAT);
    lumiere.preparer((peripherique, file), ecran, &confie.lumiere);
    let cible = banc_gpu::cible(peripherique, (l, h));
    let vue = cible.create_view(&Default::default());
    let lot = |quoi: usize| {
        let debut = Instant::now();
        for _ in 0..IMAGES {
            let mut encodeur = peripherique.create_command_encoder(&Default::default());
            if quoi == 2 {
                lumiere.illuminer(&mut encodeur);
            }
            banc_gpu::passe(&mut encodeur, &vue, wgpu::Color::BLACK, |p| match quoi {
                1 => {
                    lueurs.poser(p);
                    lueurs.poser_le_monde(p);
                }
                2 => lumiere.poser(p),
                _ => {}
            });
            file.submit(Some(encodeur.finish()));
        }
        let attendre = wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        };
        let _ = peripherique.poll(attendre);
        debut.elapsed().as_secs_f64() * 1000.0 / f64::from(IMAGES)
    };
    let mut temps = [const { Vec::new() }; 3];
    for i in 0..=LOTS {
        for (quoi, t) in temps.iter_mut().enumerate() {
            let ms = lot(quoi);
            // Le premier lot réveille la carte : il ne compte pas.
            if i > 0 {
                t.push(ms);
            }
        }
    }
    let [vide, a, b] = temps.map(|mut t: Vec<f64>| {
        t.sort_by(f64::total_cmp);
        t[t.len() / 2]
    });
    (a - vide, b - vide)
}
