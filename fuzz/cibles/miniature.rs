//! **La miniature d'un document** (MINIATURE-2, fiche 518) : ce qu'un explorateur lance sur un fichier
//! que personne n'a ouvert. Du fichier à l'image, par le chemin même de la commande.
#![no_main]

use libfuzzer_sys::fuzz_target;
use std::time::{Duration, Instant};

fuzz_target!(|octets: &[u8]| {
    let document = std::env::temp_dir().join(format!("fuzz-{}.glucose", std::process::id()));
    std::fs::write(&document, octets).expect("un fichier temporaire");
    let limite = Instant::now() + Duration::from_secs(1);
    let _ = glucose_desktop::persist::miniature::dessiner(&document, 64, limite);
});
