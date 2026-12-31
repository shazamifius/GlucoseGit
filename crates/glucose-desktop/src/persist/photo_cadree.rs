//! **Une photo sort comme on la voit** : son cadre appliqué. Le document, lui, garde toujours la photo entière, et le cadre
//! s'y rouvre quand on veut.
//!
//! **Les pixels sont ceux que l'écran lit** ([`Recadrage::texels_lisibles`]), décodés comme lui : debout, et sous tous les
//! formats que Glucose lit. Un format sans perte (PNG, BMP) et une image transparente sortent en PNG, les autres en JPEG ;
//! une animation reste une animation. Une vidéo garde son fichier : Glucose ne sait pas en récrire une.

use crate::renderer::atelier::{admission, decoder_les_octets};
use crate::renderer::photo::Pyramide;
use glucose_core::types::{BoardImage, Recadrage};
use tiny_skia::{IntRect, Pixmap};

/// La part d'une photo que ses octets portent : son coin et ses côtés, en fractions de la photo entière.
pub type Part = (f64, f64, f64, f64);

/// Une photo telle qu'elle sort : ses octets, et la part d'elle qu'ils portent.
pub type Sortie = (Vec<u8>, Part);
const TOUTE: Part = (0.0, 0.0, 1.0, 1.0);

/// La qualité d'un JPEG récrit : celle que GIMP propose par défaut à l'export.
const QUALITE: u8 = 90;

/// **Les octets de cette photo tels qu'ils sortent**, et la part d'elle qu'ils portent : les siens mêmes si rien ne la
/// recadre. `None` : recadrée, elle ne se décode pas sur cet appareil ; elle ne sort pas, et qui l'attendait le dit.
pub fn telle_qu_on_la_voit(img: &BoardImage, octets: Vec<u8>) -> Option<Sortie> {
    if img.crop.est_entier() || img.is_video {
        return Some((octets, TOUTE));
    }
    if octets.starts_with(b"GIF8") {
        return animation(img.crop, &octets);
    }
    let photo = decoder_les_octets(&octets, admission::de_la_machine()).ok()?;
    let (largeur, _) = photo.dimensions_natives();
    let (pixels, part) = dans_le_cadre(&photo, img.crop, largeur as f32)?;
    let sans_perte = octets.starts_with(b"\x89PNG") || octets.starts_with(b"BM");
    let ecrits = match photo.opaque() && !sans_perte {
        true => en_jpeg(&pixels, QUALITE)?,
        false => pixels.encode_png().ok()?,
    };
    Some((ecrits, part))
}

/// **Ce que `cadre` montre de cette photo**, lu au niveau qui la couvre entière sur `largeur` pixels ; et la part que c'est.
pub(crate) fn dans_le_cadre(
    photo: &Pyramide,
    cadre: Recadrage,
    largeur: f32,
) -> Option<(Pixmap, Part)> {
    let (facteur, niveau) = photo.meilleur_pour(largeur)?;
    let natives = photo.dimensions_natives();
    let texels = cadre.texels_lisibles(natives, facteur);
    let [g, h, d, b] = texels.map(|t| i32::try_from(t).unwrap_or(i32::MAX - 1));
    let pixels = niveau.clone_rect(IntRect::from_ltrb(g, h, d + 1, b + 1)?)?;
    Some((pixels, part(texels, natives, facteur)))
}

/// La part que couvrent ces texels, premiers et derniers compris, d'un niveau réduit `facteur` fois.
fn part([g, h, d, b]: [u32; 4], (largeur, hauteur): (u32, u32), facteur: u32) -> Part {
    let axe = |de: u32, a: u32, n: u32| {
        let natif = |t: u32| f64::from(t.saturating_mul(facteur).min(n)) / f64::from(n.max(1));
        (natif(de), natif(a + 1) - natif(de))
    };
    let ((x, l), (y, h)) = (axe(g, d, largeur), axe(h, b, hauteur));
    (x, y, l, h)
}

/// Une image opaque en JPEG : ses pixels prémultipliés valent ses couleurs.
pub(crate) fn en_jpeg(pixels: &Pixmap, qualite: u8) -> Option<Vec<u8>> {
    let rgb: Vec<u8> = (pixels.pixels().iter())
        .flat_map(|p| [p.red(), p.green(), p.blue()])
        .collect();
    let (l, h) = (pixels.width(), pixels.height());
    let mut jpeg = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, qualite)
        .encode(&rgb, l, h, image::ExtendedColorType::Rgb8)
        .ok()?;
    Some(jpeg)
}

/// Une image animée dans son cadre : chacune de ses images, à son heure.
fn animation(cadre: Recadrage, octets: &[u8]) -> Option<Sortie> {
    use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};
    use image::{AnimationDecoder, Frame, ImageDecoder};
    /// De 1, la plus fine palette, à 30, la plus vite trouvée : celle que le format conseille.
    const PALETTE: i32 = 10;
    let lue = GifDecoder::new(std::io::Cursor::new(octets)).ok()?;
    let taille = lue.dimensions();
    let texels = cadre.texels_lisibles(taille, 1);
    let [g, h, d, b] = texels;
    let pic = admission::pic(octets.len() as u64, taille);
    admission::de_la_machine().pendant(pic, || {
        let (mut sortie, mut images) = (Vec::new(), 0);
        let mut gif = GifEncoder::new_with_speed(&mut sortie, PALETTE);
        gif.set_repeat(Repeat::Infinite).ok()?;
        for une in lue.into_frames() {
            let une = une.ok()?;
            let vue = image::imageops::crop_imm(une.buffer(), g, h, d - g + 1, b - h + 1);
            let vue = Frame::from_parts(vue.to_image(), 0, 0, une.delay());
            gif.encode_frame(vue).ok()?;
            images += 1;
        }
        drop(gif);
        (images > 0).then_some((sortie, part(texels, taille, 1)))
    })
}

#[cfg(test)]
pub(crate) mod tests;
