//! 🐞 533 — ce qu'un cadre cache ne sort pas : ni d'un export, ni d'une copie, ni vers une IA.

use super::*;
use crate::renderer::photo::orientation::tests::jpeg_marque;

/// Ce qu'on a voulu cacher : du rouge, sur les six dixièmes de gauche.
const CACHE: [u8; 4] = [220, 20, 20, 255];
/// Ce qu'on montre : du bleu.
const MONTRE: [u8; 4] = [20, 20, 220, 255];

/// Une photo de 100 × 40 dont tout ce qui est à gauche de 60 est à cacher.
pub(crate) fn a_cacher() -> image::RgbaImage {
    image::RgbaImage::from_fn(100, 40, |x, _| {
        image::Rgba(if x < 60 { CACHE } else { MONTRE })
    })
}

/// Cette image dans ce format.
pub(crate) fn en(img: &image::RgbaImage, format: image::ImageFormat) -> Vec<u8> {
    let mut o = std::io::Cursor::new(Vec::new());
    let img = image::DynamicImage::ImageRgba8(img.clone());
    let img = match format {
        image::ImageFormat::Jpeg => image::DynamicImage::ImageRgb8(img.to_rgb8()),
        _ => img,
    };
    img.write_to(&mut o, format).expect("encodée");
    o.into_inner()
}

/// Un nœud dont le cadre ne montre que le bleu.
pub(crate) fn recadree() -> BoardImage {
    let mut img = BoardImage::new("p", 0.0, 0.0, 40.0, 40.0);
    (img.original_width, img.original_height) = (100.0, 40.0);
    img.crop = Recadrage::depuis_les_marges(0.6, 0.0, 0.0, 0.0);
    img
}

/// **Rien de ce qui est caché n'est dans ces octets** : aucun pixel plus rouge que bleu, dans aucune de leurs images ; et
/// leur taille.
pub(crate) fn rien_de_cache(octets: &[u8]) -> (u32, u32) {
    let lue = image::load_from_memory(octets).expect("lisible").to_rgba8();
    let rouges = lue.pixels().filter(|p| p[3] > 0 && p[0] > p[2]).count();
    assert_eq!(rouges, 0, "des pixels cachés sont sortis");
    lue.dimensions()
}

/// **Seuls les pixels du cadre sortent**, sans perte d'un PNG, en JPEG d'un JPEG ; et la part dite est la leur.
#[test]
fn cadre_533_seuls_les_pixels_du_cadre_sortent() {
    use image::ImageFormat::{Bmp, Jpeg, Png, WebP};
    for (format, debut) in [
        (Png, &b"\x89PNG"[..]),
        (Bmp, b"\x89PNG"),
        (Jpeg, b"\xFF\xD8\xFF"),
        (WebP, b"\xFF\xD8\xFF"),
    ] {
        let entiere = en(&a_cacher(), format);
        let (octets, part) = telle_qu_on_la_voit(&recadree(), entiere).expect("décodée");
        assert!(octets.starts_with(debut), "{format:?}");
        // Un JPEG déborde de sa couleur sur les carrés voisins, avant même qu'on le recadre : un bleu à peine rougi.
        assert_eq!(rien_de_cache(&octets), (40, 40), "{format:?}");
        let (x, y, l, h) = part;
        assert!((x - 0.6).abs() < 1e-9 && y == 0.0, "{part:?}");
        assert!((l - 0.4).abs() < 1e-9 && h == 1.0, "{part:?}");
    }
    let (octets, _) = telle_qu_on_la_voit(&recadree(), en(&a_cacher(), Png)).expect("décodée");
    let lue = image::load_from_memory(&octets)
        .expect("lisible")
        .to_rgba8();
    assert!(lue.pixels().all(|p| p.0 == MONTRE), "sans perte");
}

/// **Un bord au milieu d'un pixel** : la part dite est celle des pixels écrits, pas celle du cadre — la photo ne glisse pas.
#[test]
fn cadre_533_la_part_est_celle_des_pixels() {
    let mut img = recadree();
    img.crop = Recadrage::depuis_les_marges(0.608, 0.26, 0.103, 0.11);
    let octets = en(&a_cacher(), image::ImageFormat::Png);
    let (octets, (x, y, l, h)) = telle_qu_on_la_voit(&img, octets).expect("décodée");
    let (largeur, hauteur) = rien_de_cache(&octets);
    let entier = |v: f64| (v - v.round()).abs() < 1e-9;
    assert!(entier(x * 100.0) && entier(y * 40.0), "{x} {y}");
    assert!((l * 100.0 - f64::from(largeur)).abs() < 1e-9);
    assert!((h * 40.0 - f64::from(hauteur)).abs() < 1e-9);
    // À un demi-pixel du cadre au plus.
    assert!((x - 0.608).abs() <= 0.005 + 1e-9 && (y - 0.26).abs() <= 0.0125 + 1e-9);
}

/// **Une photo de téléphone debout** : le cadre est posé sur la photo droite, et elle sort droite. Le haut des pixels
/// écrits est noir, le bas blanc ; tournée d'un quart, la droite est noire.
#[test]
fn cadre_533_une_photo_debout_se_recadre_debout() {
    let mut img = BoardImage::new("p", 0.0, 0.0, 16.0, 64.0);
    (img.original_width, img.original_height) = (32.0, 64.0);
    img.crop = Recadrage::depuis_les_marges(0.5, 0.0, 0.0, 0.0);
    let (octets, _) = telle_qu_on_la_voit(&img, jpeg_marque((64, 32), 6)).expect("décodée");
    let lue = image::load_from_memory(&octets)
        .expect("lisible")
        .to_luma8();
    assert_eq!(lue.dimensions(), (16, 64));
    let clairs = lue.pixels().filter(|p| p[0] > 128).count();
    assert_eq!(clairs, 0, "la moitié blanche est restée");
}

/// **Une animation reste une animation**, chacune de ses images dans le cadre, à son heure.
#[test]
fn cadre_533_une_animation_se_recadre_image_par_image() {
    use image::codecs::gif::{GifDecoder, GifEncoder};
    use image::{AnimationDecoder, Delay, Frame};
    let mut octets = Vec::new();
    {
        let mut gif = GifEncoder::new(&mut octets);
        for ms in [100, 250, 400] {
            let heure = Delay::from_numer_denom_ms(ms, 1);
            let une = Frame::from_parts(a_cacher(), 0, 0, heure);
            gif.encode_frame(une).expect("encodée");
        }
    }
    let (octets, _) = telle_qu_on_la_voit(&recadree(), octets).expect("décodée");
    let lue = GifDecoder::new(std::io::Cursor::new(&octets)).expect("une GIF");
    let images = lue.into_frames().collect_frames().expect("ses images");
    let heures: Vec<u32> = (images.iter())
        .map(|i| i.delay().numer_denom_ms())
        .map(|(n, d)| n / d)
        .collect();
    assert_eq!(heures, [100, 250, 400]);
    for i in &images {
        assert_eq!(i.buffer().dimensions(), (40, 40));
        assert!(i.buffer().pixels().all(|p| p[2] > p[0]), "rien de caché");
    }
}

/// **Rien ne se récrit sans raison** : une photo que rien ne recadre garde ses octets, une vidéo aussi. Et ce qui ne se
/// décode pas ne sort pas entier : il ne sort pas.
#[test]
fn cadre_533_entiere_elle_garde_ses_octets_illisible_elle_ne_sort_pas() {
    let octets = en(&a_cacher(), image::ImageFormat::Jpeg);
    let mut img = recadree();
    img.crop = Recadrage::ENTIER;
    assert_eq!(
        telle_qu_on_la_voit(&img, octets.clone()),
        Some((octets.clone(), TOUTE))
    );
    let mut video = recadree();
    video.is_video = true;
    assert_eq!(
        telle_qu_on_la_voit(&video, b"mp4".to_vec()),
        Some((b"mp4".to_vec(), TOUTE))
    );
    assert_eq!(telle_qu_on_la_voit(&recadree(), b"rien".to_vec()), None);
    assert_eq!(telle_qu_on_la_voit(&recadree(), b"GIF89a".to_vec()), None);
}
