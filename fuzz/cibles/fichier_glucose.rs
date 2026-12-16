//! **Un fichier `.glucose` entier** — le conteneur, sa table de sections, l'histoire : ce qu'ouvre
//! un fichier reçu d'un inconnu.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|octets: &[u8]| {
    let _ = glucose_core::persist::decode(octets);
    let _ = glucose_core::persist::asset_section_count(octets);
});
