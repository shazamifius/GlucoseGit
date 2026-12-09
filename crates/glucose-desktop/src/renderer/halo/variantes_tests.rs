//! **Quelle écriture de `composer` va le plus vite sur chaque puce ?** (🐞 62, fiche 291)
//!
//! La boucle plate (f5fe9a93) a triplé le temps d'une lueur plein écran sur la puce Apple (banc
//! alterné, macos-15). Ici, des écritures de la même loi côte à côte, **exactes au bit** (l'épreuve
//! les compare), et un banc qui les mesure sur la machine où il tourne.

use super::pixels::{composer_a_plat, Teinte};

const PAR_CANAL: u64 = 0x00FF_00FF_00FF_00FF;

/// Le mélange d'un canal : la loi de [`composer_a_plat`].
#[inline(always)]
fn melanger(d: u8, cn: u16, reste: u16) -> u8 {
    let biaise = u16::from(d) * reste + cn + 128;
    ((biaise + (biaise >> 8)) >> 8) as u8
}

/// V0 — l'ancienne : un pixel par mot de 64 bits (ce que la boucle plate a remplacé).
fn en_mots(pixels: &mut [[u8; 4]], niveaux: &[u16], rgb: (u8, u8, u8)) {
    let t = u64::from(rgb.0) | u64::from(rgb.1) << 16 | u64::from(rgb.2) << 32 | 255 << 48;
    for (pixel, &n) in pixels.iter_mut().zip(niveaux) {
        let d = u64::from(u32::from_le_bytes(*pixel));
        let d = (d | d << 16) & 0x0000_FFFF_0000_FFFF;
        let d = (d | d << 8) & PAR_CANAL;
        let n = u64::from(n);
        let biaise = d * (255 - n) + t * n + 0x0080_0080_0080_0080;
        let c = ((biaise + ((biaise >> 8) & PAR_CANAL)) >> 8) & PAR_CANAL;
        let c = (c | c >> 8) & 0x0000_FFFF_0000_FFFF;
        *pixel = ((c | c >> 16) as u32).to_le_bytes();
    }
}

/// V2 — pixel par pixel, quatre canaux d'un tableau : la boucle intérieure est de longueur fixe.
fn par_pixel(pixels: &mut [[u8; 4]], niveaux: &[u16], rgb: (u8, u8, u8)) {
    let t = [rgb.0, rgb.1, rgb.2, 255].map(u16::from);
    for (pixel, &n) in pixels.iter_mut().zip(niveaux) {
        let reste = 255 - n;
        for k in 0..4 {
            pixel[k] = melanger(pixel[k], t[k] * n, reste);
        }
    }
}

/// V3 — comme la boucle plate, mais le niveau est étalé sur les octets d'un coup (un tableau de
/// quatre `u16` par pixel, sans tampon à remplir) et le canal de la teinte tourne sur quatre.
fn plat_sans_tampon(pixels: &mut [[u8; 4]], niveaux: &[u16], rgb: (u8, u8, u8)) {
    let t = [rgb.0, rgb.1, rgb.2, 255].map(u16::from);
    for (pixel, &n) in pixels.iter_mut().zip(niveaux) {
        let reste = 255 - n;
        let [a, b, c, d] = *pixel;
        *pixel = [
            melanger(a, t[0] * n, reste),
            melanger(b, t[1] * n, reste),
            melanger(c, t[2] * n, reste),
            melanger(d, t[3] * n, reste),
        ];
    }
}

/// V1 — la boucle plate d'aujourd'hui.
fn plat(pixels: &mut [[u8; 4]], niveaux: &[u16], rgb: (u8, u8, u8)) {
    composer_a_plat(pixels, niveaux, &Teinte::de(rgb));
}

type Variante = fn(&mut [[u8; 4]], &[u16], (u8, u8, u8));
const VARIANTES: [(&str, Variante); 4] = [
    ("V0 mots (l'ancienne)", en_mots),
    ("V1 plat (f5fe9a93)", plat),
    ("V2 pixel par pixel, 4 canaux", par_pixel),
    ("V3 quatre canaux dépliés", plat_sans_tampon),
];

/// Une rangée de `n` pixels et ses niveaux, déterministes, tous les niveaux de 0 à 255.
fn rangee(n: usize) -> (Vec<[u8; 4]>, Vec<u16>) {
    let pixels = (0..n)
        .map(|i| {
            let x = (i as u32).wrapping_mul(2_654_435_761);
            x.to_le_bytes()
        })
        .collect();
    let niveaux = (0..n)
        .map(|i| ((i * 37 + (i >> 3) * 11) % 256) as u16)
        .collect();
    (pixels, niveaux)
}

/// **Toutes les écritures donnent les mêmes pixels, au bit près.**
#[test]
fn variantes_1_toutes_donnent_les_memes_pixels() {
    let (pixels, niveaux) = rangee(2563);
    for rgb in [(220, 120, 180), (0, 0, 0), (255, 255, 255), (1, 254, 128)] {
        let mut attendu = pixels.clone();
        en_mots(&mut attendu, &niveaux, rgb);
        for (nom, f) in VARIANTES {
            let mut obtenu = pixels.clone();
            f(&mut obtenu, &niveaux, rgb);
            assert_eq!(obtenu, attendu, "{nom} diffère de l'ancienne pour {rgb:?}");
        }
    }
}

/// **Le banc** : nanosecondes par pixel, le meilleur de sept lots, par écriture.
#[test]
#[ignore = "mesure un temps : sensible à la charge de la machine"]
fn banc_variantes_de_composer() {
    let (pixels, niveaux) = rangee(2560);
    for (nom, f) in VARIANTES {
        let mut meilleur = f64::MAX;
        for _ in 0..7 {
            let mut p = pixels.clone();
            let debut = std::time::Instant::now();
            for _ in 0..4000 {
                f(
                    std::hint::black_box(&mut p),
                    std::hint::black_box(&niveaux),
                    (220, 120, 180),
                );
            }
            let ns = debut.elapsed().as_secs_f64() * 1e9 / (4000.0 * 2560.0);
            meilleur = meilleur.min(ns);
        }
        println!("  {nom} : {meilleur:.3} ns par pixel");
    }
}
