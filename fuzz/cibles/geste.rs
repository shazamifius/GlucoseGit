//! **Un geste et un instantané de l'histoire**, tels qu'un autre appareil les apporte.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|octets: &[u8]| {
    let _ = glucose_core::persist::histoire::lire_geste(octets);
    let _ = glucose_core::persist::histoire::lire_instantane(octets);
});
