//! **Une image collée**, lue des octets que l'autre application a posés : un fichier d'image, ou le bitmap de Windows
//! (`CF_DIBV5`).
//!
//! `arboard` les décodait sans borne : quelques octets annoncent une image de trente mille points de côté, et sa place se
//! réservait avant qu'on sache si les points y sont (🐞 304). Le décodeur est le même ; il a maintenant une limite.

use super::selection::{Image, Pixels};
#[cfg(any(windows, test))]
use image::codecs::bmp::BmpDecoder;
use image::{
    DynamicImage, ImageDecoder, ImageError, ImageFormat, ImageReader, ImageResult, Limits,
};
use std::io::Cursor;

/// Un `BITMAPV5HEADER`, et où il dit ses champs.
#[cfg(any(windows, test))]
const ENTETE: usize = 124;
#[cfg(any(windows, test))]
const PROFONDEUR: usize = 14;
#[cfg(any(windows, test))]
const COMPRESSION: usize = 16;
#[cfg(any(windows, test))]
const MASQUES: usize = 40;

/// **Ces octets sont une image**, et la voici : tels quels si c'est un format qu'un document garde, ses pixels sinon (un bitmap,
/// un TIFF, bien plus lourds). Elle se décode en entier ici, hors du fil qui dessine : une image tronquée laisse sa place au
/// texte copié avec elle, au lieu de se poser grise.
pub fn lire(octets: Vec<u8>) -> Result<Image, String> {
    let lecteur = (ImageReader::new(Cursor::new(&octets)).with_guessed_format())
        .map_err(|e| e.to_string())?;
    let format = lecteur.format();
    let pixels = decoder(lecteur.into_decoder())?;
    use ImageFormat::{Gif, Jpeg, Png, WebP};
    Ok(match format {
        Some(Png | Jpeg | Gif | WebP) => Image::Octets(octets),
        _ => Image::Pixels(pixels),
    })
}

/// Une image lue, en pixels.
pub fn en_pixels(image: Image) -> Result<Pixels, String> {
    match image {
        Image::Pixels(p) => Ok(p),
        Image::Octets(o) => {
            let lecteur = ImageReader::new(Cursor::new(&o)).with_guessed_format();
            decoder(
                lecteur
                    .map_err(ImageError::IoError)
                    .and_then(ImageReader::into_decoder),
            )
        }
    }
}

#[cfg(any(windows, test))]
pub fn lire_un_bitmap(mut octets: Vec<u8>) -> Result<Pixels, String> {
    if octets.len() < ENTETE {
        return Err("l'image collée est incomplète".into());
    }
    dire_la_transparence(&mut octets);
    decoder(BmpDecoder::new_without_file_header(Cursor::new(&octets)))
}

/// La limite d'`image` : 512 Mio, une photo de cent trente millions de points.
fn decoder<D: ImageDecoder>(lu: ImageResult<D>) -> Result<Pixels, String> {
    let borne = |mut d: D| {
        let mut limites = Limits::default();
        limites.reserve(d.total_bytes())?;
        d.set_limits(limites)?;
        DynamicImage::from_decoder(d)
    };
    let image = lu.and_then(borne).map_err(|e| e.to_string())?.into_rgba8();
    Ok(Pixels {
        width: image.width() as usize,
        height: image.height() as usize,
        bytes: image.into_raw(),
    })
}

/// Chrome et ce qui en vient posent trente-deux bits par point en disant « sans masque », avec une transparence qui compte :
/// l'en-tête est récrit pour le dire (repris d'`arboard`). Un bitmap « avec masques » en répète trois après son en-tête, que le
/// décodeur saute : celui-ci n'en a pas, il lui en faut, sinon l'image se lirait trois points trop loin.
#[cfg(any(windows, test))]
fn dire_la_transparence(dib: &mut Vec<u8>) {
    const SANS_MASQUE: u32 = 0;
    const AVEC_MASQUES: u32 = 3;
    let lire = |d: &[u8], ou: usize| d[ou..].first_chunk().map_or(0, |o| u32::from_le_bytes(*o));
    let ecrire = |d: &mut [u8], ou: usize, v: u32| d[ou..ou + 4].copy_from_slice(&v.to_le_bytes());
    let trente_deux = lire(dib, PROFONDEUR) & 0xffff == 32;
    let alpha = lire(dib, MASQUES + 12) == 0xff00_0000;
    if !trente_deux || lire(dib, COMPRESSION) != SANS_MASQUE || !alpha {
        return;
    }
    let couleurs = [0x00ff_0000u32, 0xff00, 0xff];
    let vides = (0..3).all(|i| lire(dib, MASQUES + 4 * i) == 0);
    ecrire(dib, COMPRESSION, AVEC_MASQUES);
    for (i, masque) in couleurs.into_iter().enumerate().filter(|_| vides) {
        ecrire(dib, MASQUES + 4 * i, masque);
    }
    let masques = dib[MASQUES..MASQUES + 12].to_vec();
    dib.splice(ENTETE..ENTETE, masques);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un bitmap de deux points de large sur un, trente-deux bits, tel que Chrome le pose : rouge à moitié transparent, bleu.
    fn bitmap(largeur: i32, hauteur: i32) -> Vec<u8> {
        let mut d = vec![0u8; ENTETE];
        d[..4].copy_from_slice(&(ENTETE as u32).to_le_bytes());
        d[4..8].copy_from_slice(&largeur.to_le_bytes());
        d[8..12].copy_from_slice(&hauteur.to_le_bytes());
        d[12] = 1;
        d[PROFONDEUR] = 32;
        d[MASQUES + 12..MASQUES + 16].copy_from_slice(&0xff00_0000u32.to_le_bytes());
        d.extend([0, 0, 255, 128, 255, 0, 0, 255]);
        d
    }

    #[test]
    fn collee_304_le_bitmap_de_chrome_garde_sa_transparence() {
        let lu = lire_un_bitmap(bitmap(2, 1)).expect("se lit");
        assert_eq!((lu.width, lu.height), (2, 1));
        assert_eq!(lu.bytes, [255, 0, 0, 128, 0, 0, 255, 255]);
    }

    /// **🐞 463 : ce que l'autre application a posé se garde octet pour octet**, dans les formats qu'un document garde ; un
    /// bitmap, bien plus lourd, rend ses pixels.
    #[test]
    fn collee_463_les_octets_se_gardent() {
        let rouge = image::RgbImage::from_pixel(3, 2, image::Rgb([9, 8, 7]));
        for (format, garde) in [
            (ImageFormat::Png, true),
            (ImageFormat::Jpeg, true),
            (ImageFormat::Gif, true),
            (ImageFormat::Bmp, false),
        ] {
            let mut ecrit = Cursor::new(Vec::new());
            rouge.write_to(&mut ecrit, format).expect("écrit");
            let octets = ecrit.into_inner();
            let lue = lire(octets.clone()).expect("se lit");
            assert_eq!(lue == Image::Octets(octets.clone()), garde, "{format:?}");
            let p = en_pixels(lue).expect("ses pixels");
            assert_eq!((p.width, p.height), (3, 2));
            assert!(
                lire(octets[..octets.len() / 2].to_vec()).is_err(),
                "{format:?} tronqué"
            );
        }
    }

    /// Ce qu'elle annonce dépasse la limite : refusée d'après son en-tête, avant de prendre la mémoire.
    #[test]
    fn collee_304_une_image_qui_ment_sur_sa_surface_est_refusee() {
        let dit = |e: Result<Pixels, String>| e.expect_err("refusée").to_lowercase();
        let trop = dit(lire_un_bitmap(bitmap(30_000, 30_000)));
        assert!(
            trop.contains("memory limit") || trop.contains("limit"),
            "{trop}"
        );
        assert!(
            lire_un_bitmap(bitmap(200, 200)).is_err(),
            "les points n'y sont pas"
        );
        assert!(lire_un_bitmap(vec![124, 0, 0, 0]).is_err());
        let entete = [
            &30_000u32.to_be_bytes()[..],
            &30_000u32.to_be_bytes(),
            &[8, 6, 0, 0, 0],
        ]
        .concat();
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend(&entete);
        let mut crc = crc_de(&[&b"IHDR"[..], &entete].concat())
            .to_be_bytes()
            .to_vec();
        png.append(&mut crc);
        png.extend(b"\0\0\0\0IDAT\x35\xaf\x06\x1e");
        let trop = lire(png).expect_err("refusée").to_lowercase();
        assert!(trop.contains("limit"), "{trop}");
    }

    /// Le CRC d'un morceau de PNG.
    fn crc_de(octets: &[u8]) -> u32 {
        !octets.iter().fold(u32::MAX, |c, o| {
            (0..8).fold(c ^ u32::from(*o), |c, _| (c >> 1) ^ (0xedb8_8320 * (c & 1)))
        })
    }
}
