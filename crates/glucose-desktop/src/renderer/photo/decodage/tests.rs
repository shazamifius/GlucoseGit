//! Le décodage sur place donne les mêmes octets que le chemin d'avant, au bit près, pour chaque
//! couleur que Glucose lit, seize bits compris — et une image qui annonce plus que le système ne
//! peut donner est refusée, sans faire tomber Glucose (le fuzz, fiche 393).

use super::*;
use image::{ExtendedColorType, ImageEncoder};

/// Une image de `l × h` aux pixels tous différents, de `k` canaux, alpha varié s'il y en a un.
fn pixels(l: u32, h: u32, k: usize) -> Vec<u8> {
    (0..l * h)
        .flat_map(|i| (0..k).map(move |c| ((i * 37 + c as u32 * 91 + i / 7) % 256) as u8))
        .collect()
}

fn png(couleur: ExtendedColorType, (l, h): (u32, u32), brut: &[u8]) -> Vec<u8> {
    let mut sortie = Vec::new();
    image::codecs::png::PngEncoder::new(&mut sortie)
        .write_image(brut, l, h, couleur)
        .expect("png encodé");
    sortie
}

fn jpeg(couleur: ExtendedColorType, (l, h): (u32, u32), brut: &[u8]) -> Vec<u8> {
    let mut sortie = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut sortie, 90)
        .write_image(brut, l, h, couleur)
        .expect("jpeg encodé");
    sortie
}

fn decodeur(octets: &[u8]) -> impl ImageDecoder + '_ {
    image::ImageReader::new(std::io::Cursor::new(octets))
        .with_guessed_format()
        .expect("format reconnu")
        .into_decoder()
        .expect("un décodeur")
}

/// Le chemin d'avant : l'image décodée à part, sa copie en RGBA, puis la pyramide.
fn par_le_chemin_d_avant(octets: &[u8]) -> Pyramide {
    let rgba = image::load_from_memory(octets).expect("décodée").to_rgba8();
    let (l, h) = rgba.dimensions();
    Pyramide::depuis_rgba(l, h, rgba.as_raw()).expect("la pyramide")
}

/// Chaque niveau, octet pour octet.
fn niveaux(p: &Pyramide) -> Vec<Vec<u8>> {
    (0..p.niveaux_construits())
        .map(|rang| p.niveau(1 << rang).expect("tenu").data().to_vec())
        .collect()
}

/// **MEMOIRE-3 — au bit près, pour chaque couleur** : gris, gris et alpha, RGB et RGBA en PNG,
/// sur huit et seize bits — l'alpha varié éprouve la prémultiplication —, RGB et gris en JPEG.
/// Une taille impaire éprouve les bords de la pyramide.
#[test]
fn test_memoire_3_sur_place_les_memes_octets_que_le_chemin_d_avant() {
    let (l, h) = (37, 23);
    let cas = [
        (
            "png gris",
            png(ExtendedColorType::L8, (l, h), &pixels(l, h, 1)),
        ),
        (
            "png gris alpha",
            png(ExtendedColorType::La8, (l, h), &pixels(l, h, 2)),
        ),
        (
            "png rgb",
            png(ExtendedColorType::Rgb8, (l, h), &pixels(l, h, 3)),
        ),
        (
            "png rgba",
            png(ExtendedColorType::Rgba8, (l, h), &pixels(l, h, 4)),
        ),
        (
            "jpeg rgb",
            jpeg(ExtendedColorType::Rgb8, (l, h), &pixels(l, h, 3)),
        ),
        (
            "jpeg gris",
            jpeg(ExtendedColorType::L8, (l, h), &pixels(l, h, 1)),
        ),
        (
            "png gris 16",
            png(ExtendedColorType::L16, (l, h), &pixels(l, h, 2)),
        ),
        (
            "png gris alpha 16",
            png(ExtendedColorType::La16, (l, h), &pixels(l, h, 4)),
        ),
        (
            "png rgb 16",
            png(ExtendedColorType::Rgb16, (l, h), &pixels(l, h, 6)),
        ),
        (
            "png rgba 16",
            png(ExtendedColorType::Rgba16, (l, h), &pixels(l, h, 8)),
        ),
    ];
    for (nom, octets) in cas {
        let d = decodeur(&octets);
        assert!(
            Pyramide::forme_du_pixel(d.color_type()).is_some(),
            "{nom} se lit"
        );
        let sur_place = Pyramide::depuis_le_decodeur(d).expect("décodée sur place");
        assert_eq!(
            niveaux(&sur_place),
            niveaux(&par_le_chemin_d_avant(&octets)),
            "{nom}"
        );
    }
}

/// Le CRC-32 d'un bloc de PNG (ISO 3309), bit à bit.
fn crc(octets: &[u8]) -> u32 {
    let mut c = !0u32;
    for &o in octets {
        c ^= u32::from(o);
        for _ in 0..8 {
            c = if c & 1 == 1 {
                (c >> 1) ^ 0xEDB8_8320
            } else {
                c >> 1
            };
        }
    }
    !c
}

/// **Trouvé par le fuzz** (`fuzz/cibles/image.rs`, 17/12, fiche 393) : une vraie PNG de seize
/// bits dont l'en-tête annonce 131 096 × 234 881 048 pixels — 246 To. Le chemin d'`image`
/// (`DynamicImage::from_decoder`) les allouait sans limite, et l'allocation refusée arrêtait le
/// processus : cette épreuve tombait avec lui. Désormais refusée, sans rien faire tomber.
#[test]
fn test_seize_bits_qui_annoncent_trop_sont_refuses() {
    let mut octets = png(ExtendedColorType::Rgba16, (5, 3), &pixels(5, 3, 8));
    // L'en-tête (IHDR) : sa longueur et son nom (8 à 15), la largeur et la hauteur (16 à 23),
    // puis cinq octets, puis son CRC (29 à 32), refait pour que seul le mensonge reste.
    octets[16..20].copy_from_slice(&131_096u32.to_be_bytes());
    octets[20..24].copy_from_slice(&234_881_048u32.to_be_bytes());
    let somme = crc(&octets[12..29]);
    octets[29..33].copy_from_slice(&somme.to_be_bytes());
    let d = decodeur(&octets);
    assert_eq!(d.dimensions(), (131_096, 234_881_048));
    assert!(Pyramide::depuis_le_decodeur(d).is_none());
}
