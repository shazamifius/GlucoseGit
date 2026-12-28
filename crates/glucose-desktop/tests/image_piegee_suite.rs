//! **Un en-tête forgé ne prend pas la mémoire de la machine** (LIGNES-1, 🐞 430) : un PNG de 2 855 octets, trouvé
//! par le fuzz le 28/12, annonce deux milliards de lignes de vingt-quatre points. Glucose le refuse sans
//! jamais demander d'un coup plus que ce que la machine a.

use glucose_desktop::memoire::Memoire;
use glucose_desktop::renderer::atelier::{admission::Admission, decoder_les_octets};
use std::alloc::{GlobalAlloc, Layout, System};

const MACHINE: u64 = 2 << 30;

/// L'allocateur du système, sur une machine qui n'a que [`MACHINE`] : au-delà, il refuse, et l'épreuve
/// tombe au lieu de remplir celle où elle tourne.
struct Petite;

// SAFETY: chaque appel va tel quel à l'allocateur du système, ou rend nul, ce qu'un allocateur a le droit
// de faire.
unsafe impl GlobalAlloc for Petite {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if l.size() as u64 > MACHINE {
            return std::ptr::null_mut();
        }
        // SAFETY: les garanties de l'appelant sont celles que le système demande.
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: `p` vient de `System.alloc`, avec le même `l`.
        unsafe { System.dealloc(p, l) }
    }
}

#[global_allocator]
static PETITE: Petite = Petite;

const ENFANT: &str = "GLUCOSE_IMAGE_PIEGEE";

/// Une allocation refusée arrête le processus : la lecture se fait donc dans un autre, le même programme
/// relancé, et c'est l'épreuve qui dit qu'il est mort.
#[test]
fn deux_milliards_de_lignes_annoncees_ne_prennent_pas_la_memoire() {
    if std::env::var_os(ENFANT).is_some() {
        lire_l_image();
    } else {
        let moi = std::env::current_exe().expect("ce programme");
        let enfant = std::process::Command::new(moi).env(ENFANT, "1").output();
        let enfant = enfant.expect("un second processus");
        let dit = String::from_utf8_lossy(&enfant.stderr);
        assert!(enfant.status.success(), "l'image l'a arrêté : {dit}");
    }
}

fn lire_l_image() {
    let octets = include_bytes!("../../../fuzz/graines/image/deux-milliards-de-lignes.png");
    let porte = Admission::avec(|| {
        Some(Memoire {
            totale: MACHINE,
            disponible: MACHINE,
        })
    });
    assert!(decoder_les_octets(octets, &porte).is_err());
}
