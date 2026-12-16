//! **Un document JSON de Glucose Tauri**, abîmé ou forgé.
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|octets: &[u8]| {
    let _ = glucose_core::persist::tauri::lire(octets);
});
