//! **Les lignes d'un PNG**, réglé comme `image` le règle : un à quatre bits par point s'étalent
//! sur huit, une palette devient ses couleurs, et seize bits restent seize bits.

use super::{Lignes, Photo};
use image::metadata::Orientation;
use png::{BitDepth, ColorType, Reader, Transformations};
use std::io::Cursor;

struct Png<'a> {
    lecteur: Reader<Cursor<&'a [u8]>>,
    seize_bits: bool,
}

/// `None` pour un PNG entrelacé : ses lignes arrivent en sept passes, chacune de toute l'image.
pub(super) fn ouvrir(octets: &[u8]) -> Option<Photo<'_>> {
    let limites = png::Limits { bytes: usize::MAX };
    let mut decodeur = png::Decoder::new_with_limits(Cursor::new(octets), limites);
    decodeur.set_transformations(Transformations::EXPAND);
    let lecteur = decodeur.read_info().ok()?;
    let entete = lecteur.info();
    if entete.interlaced {
        return None;
    }
    let dimensions = (entete.width, entete.height);
    let orientation = entete
        .exif_metadata
        .as_ref()
        .and_then(|e| Orientation::from_exif_chunk(e))
        .unwrap_or(Orientation::NoTransforms);
    let (couleur, bits) = lecteur.output_color_type();
    let canaux = match couleur {
        ColorType::Grayscale => 1,
        ColorType::GrayscaleAlpha => 2,
        ColorType::Rgb => 3,
        ColorType::Rgba => 4,
        ColorType::Indexed => return None,
    };
    let taille = match bits {
        BitDepth::Eight => 1,
        BitDepth::Sixteen => 2,
        _ => return None,
    };
    Some(Photo {
        lignes: Box::new(Png {
            lecteur,
            seize_bits: taille == 2,
        }),
        dimensions,
        forme: (canaux, taille),
        orientation,
    })
}

impl Lignes for Png<'_> {
    fn lire(&mut self, verser: &mut dyn FnMut(&[u8])) -> Option<()> {
        let largeur = self.lecteur.info().width;
        let mut ligne = Vec::new();
        let octets = self.lecteur.output_line_size(largeur)?;
        ligne.try_reserve_exact(octets).ok()?;
        ligne.resize(octets, 0);
        while self.lecteur.read_row(&mut ligne).ok()?.is_some() {
            if self.seize_bits {
                // Un PNG range ses canaux du fort au faible.
                for canal in ligne.as_chunks_mut::<2>().0 {
                    *canal = u16::from_be_bytes(*canal).to_ne_bytes();
                }
            }
            verser(&ligne);
        }
        Some(())
    }
}
