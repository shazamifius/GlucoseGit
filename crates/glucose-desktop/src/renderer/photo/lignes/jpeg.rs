//! **Les lignes d'un JPEG ordinaire**, réglé comme `image` le règle : gris ou RGB, et un fichier
//! abîmé montre ce qu'il a.

use super::{Lignes, Photo};
use image::metadata::Orientation;
use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
use zune_jpeg::{JpegDecoder, ScanlineReadStatus};

struct Jpeg<'a> {
    octets: &'a [u8],
    decodeur: JpegDecoder<ZCursor<&'a [u8]>>,
    par_ligne: usize,
}

/// `None` pour un JPEG progressif, ou dont les couleurs se suivent au lieu de se mêler : le
/// décodeur en garde toute l'image avant d'en rendre la première ligne.
pub(super) fn ouvrir(octets: &[u8]) -> Option<Photo<'_>> {
    let (decodeur, canaux) = decodeur(octets)?;
    if decodeur.buffers_all_coefficients()? {
        return None;
    }
    let (largeur, hauteur) = decodeur.dimensions()?;
    let orientation = decodeur
        .exif()
        .and_then(|e| Orientation::from_exif_chunk(e))
        .unwrap_or(Orientation::NoTransforms);
    Some(Photo {
        lignes: Box::new(Jpeg {
            octets,
            decodeur,
            par_ligne: largeur * canaux,
        }),
        dimensions: (u32::try_from(largeur).ok()?, u32::try_from(hauteur).ok()?),
        forme: (canaux, 1),
        orientation,
    })
}

/// Le décodeur de ces octets, son en-tête lu, et les canaux de ses lignes.
fn decodeur(octets: &[u8]) -> Option<(JpegDecoder<ZCursor<&[u8]>>, usize)> {
    let options = DecoderOptions::default()
        .set_strict_mode(false)
        .set_max_width(usize::MAX)
        .set_max_height(usize::MAX);
    let mut decodeur = JpegDecoder::new_with_options(ZCursor::new(octets), options);
    decodeur.decode_headers().ok()?;
    let (sortie, canaux) = match decodeur.input_colorspace()? {
        ColorSpace::Luma => (ColorSpace::Luma, 1),
        _ => (ColorSpace::RGB, 3),
    };
    decodeur.set_options(options.jpeg_set_out_colorspace(sortie));
    Some((decodeur, canaux))
}

/// Donne ses lignes à partir de la `dues`-ième, qui avance. `None` : les octets s'arrêtent avant
/// la fin de l'image, ou ne se lisent pas.
fn derouler(
    decodeur: &mut JpegDecoder<ZCursor<&[u8]>>,
    par_ligne: usize,
    dues: &mut usize,
    verser: &mut dyn FnMut(&[u8]),
) -> Option<()> {
    // Seize lignes : le plus haut bloc qu'un JPEG code d'un coup.
    let mut lot = vec![0; par_ligne * 16];
    let mut lignes = decodeur.scanline_output();
    let mut lues = 0;
    loop {
        match lignes.read_scanlines(&mut lot, par_ligne).ok()? {
            ScanlineReadStatus::RowsProcessed { rows } => {
                for ligne in lot.chunks_exact(par_ligne).take(rows) {
                    if lues == *dues {
                        verser(ligne);
                        *dues += 1;
                    }
                    lues += 1;
                }
            }
            ScanlineReadStatus::Complete => return Some(()),
            _ => return None,
        }
    }
}

impl Lignes for Jpeg<'_> {
    fn lire(&mut self, verser: &mut dyn FnMut(&[u8])) -> Option<()> {
        let mut dues = 0;
        if derouler(&mut self.decodeur, self.par_ligne, &mut dues, verser).is_some() {
            return Some(());
        }
        // Coupé avant sa fin, il attend une suite qui ne viendra pas. On la lui dit : la marque de
        // fin, et il montre ce qu'il a, comme lu en entier. Les lignes déjà données restent.
        const FIN: [u8; 2] = [0xFF, 0xD9];
        let mut fini = Vec::new();
        fini.try_reserve_exact(self.octets.len() + FIN.len()).ok()?;
        fini.extend_from_slice(self.octets);
        fini.extend_from_slice(&FIN);
        let (mut decodeur, _) = decodeur(&fini)?;
        derouler(&mut decodeur, self.par_ligne, &mut dues, verser)
    }
}
