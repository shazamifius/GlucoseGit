//! **Une grande carte reliée**, écrite dans un vrai document : des amas de textes, de membranes et de photos sans
//! fichier, joints par de longues flèches. Toujours la même pour un même nombre : deux mesures se comparent.
//!
//! ```text
//! cargo run --profile essai -p glucose-desktop --example fabriquer_une_grande_carte -- <sortie.glucose> [nombre]
//! ```

use glucose_core::synth::{document, Shape};
use glucose_core::types::AssetStore;

/// La densité du banc d'une image (`bench_frame`), la même à toutes les tailles.
fn cote(nombre: usize) -> f64 {
    2_000.0 * (nombre as f64).sqrt()
}

fn main() {
    let mut mots = std::env::args().skip(1);
    let Some(sortie) = mots.next() else {
        eprintln!("usage : fabriquer_une_grande_carte <sortie.glucose> [nombre]");
        std::process::exit(2);
    };
    let nombre = mots.next().and_then(|n| n.parse().ok()).unwrap_or(10_000);
    let carte = document(nombre, cote(nombre), Shape::Wikipedia, 0x091a_c05e);
    let octets = glucose_core::persist::encode(&carte.project, &AssetStore::new(), 0);
    match std::fs::write(&sortie, &octets) {
        Ok(()) => println!("{nombre} nœuds, {} octets : {sortie}", octets.len()),
        Err(e) => {
            eprintln!("{sortie} : {e}");
            std::process::exit(1);
        }
    }
}
