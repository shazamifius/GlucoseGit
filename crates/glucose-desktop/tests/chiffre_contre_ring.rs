//! **Notre ChaCha20-Poly1305 contre une bibliothèque de référence** (vitrine 2½ B, fiche 362) :
//! `glucose_core::chiffre` (écrit à la main, sans dépendance) doit sceller **au bit près** comme
//! `ring` (issu de BoringSSL), et ouvrir ce que `ring` scelle — sur des centaines de clés, nonces,
//! données associées et longueurs tirés d'une graine fixe. `ring` n'entre jamais dans l'application
//! (decisions/27) ; hors Windows seulement, où `rustls` le compile déjà.
//!
//! **Et notre SHA-256** (`glucose_core::hash`), d'un seul coup comme par morceaux : il tire les clés d'un canevas
//! partagé de son code d'invitation, et garde l'empreinte de celles des IA.
#![cfg(not(windows))]

use glucose_core::chiffre::{ouvrir, sceller, CLE, NONCE};
use glucose_core::hash::{sha256, Sha256Flux};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use ring::digest::{digest, SHA256};

/// SplitMix64 : un hasard rejouable, sans caisse.
struct Hasard(u64);

impl Hasard {
    fn suivant(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn octets(&mut self, n: usize) -> Vec<u8> {
        (0..n).map(|_| self.suivant() as u8).collect()
    }
}

fn par_ring(cle: &[u8; CLE], nonce: &[u8; NONCE], associees: &[u8], clair: &[u8]) -> Vec<u8> {
    let k = LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, cle).expect("une clé"));
    let mut tampon = clair.to_vec();
    k.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(*nonce),
        Aad::from(associees),
        &mut tampon,
    )
    .expect("ring scelle");
    tampon
}

/// Les longueurs où un chiffre fait main se trompe : autour des blocs de 16 (Poly1305) et de 64
/// (ChaCha20), puis au hasard, et une grosse (plusieurs milliers de blocs).
fn longueurs(h: &mut Hasard) -> Vec<usize> {
    let mut l: Vec<usize> = (0..=130).collect();
    l.extend([191, 192, 193, 255, 256, 257, 1023, 1024, 1025]);
    l.extend((0..200).map(|_| (h.suivant() % 4096) as usize));
    l.push(300_000);
    l
}

#[test]
fn notre_chiffre_scelle_au_bit_pres_comme_ring() {
    let mut h = Hasard(0x6c75_636f_7365);
    for n in longueurs(&mut h) {
        let cle: [u8; CLE] = h.octets(CLE).try_into().unwrap();
        let nonce: [u8; NONCE] = h.octets(NONCE).try_into().unwrap();
        let m = (h.suivant() % 80) as usize;
        let associees = h.octets(m);
        let clair = h.octets(n);
        let ref_ = par_ring(&cle, &nonce, &associees, &clair);
        assert_eq!(
            sceller(&cle, &nonce, &associees, &clair),
            ref_,
            "longueur {n}"
        );
        assert_eq!(
            ouvrir(&cle, &nonce, &associees, &ref_),
            Some(clair),
            "ouvrir ce que ring scelle, {n}"
        );
    }
}

#[test]
fn ce_que_ring_refuse_nous_le_refusons() {
    let mut h = Hasard(0x0072_6566_7573);
    for _ in 0..500 {
        let cle: [u8; CLE] = h.octets(CLE).try_into().unwrap();
        let nonce: [u8; NONCE] = h.octets(NONCE).try_into().unwrap();
        let associees = h.octets(12);
        let n = 1 + (h.suivant() % 200) as usize;
        let mut scelle = par_ring(&cle, &nonce, &associees, &h.octets(n));
        let bit = (h.suivant() as usize) % (scelle.len() * 8);
        scelle[bit / 8] ^= 1 << (bit % 8);
        let k = LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &cle).unwrap());
        let mut copie = scelle.clone();
        let ring_ouvre = k
            .open_in_place(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(&associees),
                &mut copie,
            )
            .is_ok();
        assert!(!ring_ouvre, "ring refuse un bit changé");
        assert_eq!(ouvrir(&cle, &nonce, &associees, &scelle), None, "bit {bit}");
    }
}

fn empreinte_de_ring(message: &[u8]) -> [u8; 32] {
    let empreinte = digest(&SHA256, message);
    let octets: &[u8] = empreinte.as_ref();
    octets.try_into().expect("trente-deux octets")
}

/// Donne le message par morceaux de tailles tirées au hasard, du plus petit au message entier.
fn par_morceaux(h: &mut Hasard, message: &[u8]) -> [u8; 32] {
    let mut flux = Sha256Flux::new();
    let mut reste = message;
    while !reste.is_empty() {
        let n = 1 + (h.suivant() % reste.len() as u64) as usize;
        let (morceau, suite) = reste.split_at(n);
        flux.donner(morceau);
        reste = suite;
    }
    flux.finir()
}

/// Un SHA-256 fait main se trompe au bord d'un bloc de 64 octets : sa longueur s'écrit sur les huit derniers, et déborde
/// dans un second bloc dès le cinquante-sixième. Chaque bord est essayé jusqu'à 4 096 octets, puis de longs messages.
#[test]
fn notre_sha256_est_celui_de_ring() {
    let mut h = Hasard(0x0073_6861_2d32_3536);
    let mut tailles = longueurs(&mut h);
    for bloc in 1..=64 {
        tailles.extend(bloc * 64 - 10..=bloc * 64 + 1);
    }
    tailles.extend([65_535, 65_536, 65_537, 1_000_000]);
    for n in tailles {
        let message = h.octets(n);
        let attendue = empreinte_de_ring(&message);
        assert_eq!(sha256(&message), attendue, "longueur {n}");
        assert_eq!(
            par_morceaux(&mut h, &message),
            attendue,
            "par morceaux, longueur {n}"
        );
    }
}
