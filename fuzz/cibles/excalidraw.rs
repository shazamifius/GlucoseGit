//! **Un dessin d'Excalidraw**, abîmé ou forgé.
#![no_main]

use glucose_core::persist::excalidraw::{lire, Mesure, Mesures};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|octets: &[u8]| {
    let mesures = Mesures {
        note: Mesure {
            corps: 13.0,
            ligne: 16.9,
            marge: (10.0, 10.0),
        },
        texte: Mesure {
            corps: 14.0,
            ligne: 19.6,
            marge: (24.0, 16.0),
        },
    };
    if let Ok(texte) = std::str::from_utf8(octets) {
        let _ = lire(texte, mesures, str::to_string);
    }
});
