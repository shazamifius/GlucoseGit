//! **Un message du bus D-Bus** : des octets venus d'un autre programme (decisions/23).
#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|octets: &[u8]| {
    if let Some(debut) = octets.get(..16).and_then(|d| <&[u8; 16]>::try_from(d).ok()) {
        let _ = glucose_desktop::plateforme::dbus::longueur(debut);
    }
    let _ = glucose_desktop::plateforme::dbus::lire(octets);
});
