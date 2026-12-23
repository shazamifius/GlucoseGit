//! **Un canevas d'Obsidian** (JSON Canvas), abîmé ou forgé.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|octets: &[u8]| {
    if let Ok(texte) = std::str::from_utf8(octets) {
        let _ = glucose_core::persist::json_canvas::lire(texte, str::to_string);
    }
});
