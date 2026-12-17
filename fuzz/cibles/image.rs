//! **Une photo**, telle qu'un fichier, un document ou un autre appareil l'apporte : ses octets
//! décodés comme l'atelier les décode (`renderer::atelier::decoder_les_octets`), tous les
//! formats que Glucose lit (PNG, JPEG, WebP, GIF, BMP), l'orientation EXIF comprise.
//!
//! La porte de la mémoire croit la machine de 2 Gio : elle refuse ce que l'en-tête annonce
//! au-delà (fiche 393). Le fuzz tourne sous 4 Gio (`-rss_limit_mb=4096`) : ce qu'il trouve, c'est
//! un décodage qui prend **plus du double** de ce que la porte avait prévu — le pic d'`admission`
//! qui ment —, ou qui tombe.
#![no_main]

use glucose_desktop::memoire::Memoire;
use glucose_desktop::renderer::atelier::{admission::Admission, decoder_les_octets};
use libfuzzer_sys::fuzz_target;

fn machine() -> Option<Memoire> {
    let deux_gio = 2 << 30;
    Some(Memoire {
        totale: deux_gio,
        disponible: deux_gio,
    })
}

fuzz_target!(|octets: &[u8]| {
    static PORTE: std::sync::OnceLock<Admission> = std::sync::OnceLock::new();
    let porte = PORTE.get_or_init(|| Admission::avec(machine));
    let _ = decoder_les_octets(octets, porte);
});
