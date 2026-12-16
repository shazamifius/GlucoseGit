//! **Un document Automerge de Glucose Tauri** : le premier octet choisit. Pair, le reste se lit tel
//! quel ; impair, il devient le contenu d'un morceau à la somme de contrôle juste (sa nature : le
//! deuxième octet) — sans quoi la somme arrêterait presque tout avant les décodeurs.
#![no_main]

use glucose_core::persist::tauri::{self, automerge::MAGIE};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|octets: &[u8]| {
    let Some((&choix, reste)) = octets.split_first() else { return };
    if choix % 2 == 0 {
        let _ = tauri::lire(reste);
        return;
    }
    let Some((&nature, contenu)) = reste.split_first() else { return };
    let mut couvert = vec![nature % 3];
    let mut n = contenu.len() as u64;
    loop {
        let octet = (n & 0x7f) as u8;
        n >>= 7;
        couvert.push(if n == 0 { octet } else { octet | 0x80 });
        if n == 0 {
            break;
        }
    }
    couvert.extend_from_slice(contenu);
    let mut fichier = MAGIE.to_vec();
    fichier.extend_from_slice(&glucose_core::hash::sha256(&couvert)[..4]);
    fichier.extend_from_slice(&couvert);
    let _ = tauri::lire(&fichier);
});
