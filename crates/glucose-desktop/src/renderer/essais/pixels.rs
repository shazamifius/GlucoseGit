//! **Les lumières des essais, sans carte graphique** : la même loi, un pixel à la fois, par bandes. C'est plus lent qu'une lueur, et
//! l'essai le dit.

use super::Lumiere;
use crate::renderer::fils;
use tiny_skia::PixmapMut;

/// **Pose ces lumières** sur l'image, l'une après l'autre ; `zone`, la seule région qu'on repeint.
pub(crate) fn peindre(
    pixmap: &mut PixmapMut,
    lumieres: &[Lumiere],
    zone: Option<(f32, f32, f32, f32)>,
) {
    let (largeur, hauteur) = (pixmap.width() as f32, pixmap.height() as f32);
    let zone = zone.unwrap_or((0.0, 0.0, largeur, hauteur));
    let par_ligne = pixmap.width() as usize;
    for l in lumieres {
        let b = l.bornes();
        let borne = |v: f32, max: f32| v.clamp(0.0, max) as usize;
        let (x0, x1) = (
            borne(b[0].max(zone.0).floor(), largeur),
            borne(b[2].min(zone.2).ceil(), largeur),
        );
        let (y0, y1) = (
            borne(b[1].max(zone.1).floor(), hauteur),
            borne(b[3].min(zone.3).ceil(), hauteur),
        );
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let (pixels, _) = pixmap.data_mut().as_chunks_mut::<4>();
        let decoupe = fils::decoupe((y1 - y0) as u32);
        fils::par_bandes(pixels, par_ligne, (y0, y1), decoupe, |bande, premiere| {
            for (j, ligne) in bande.chunks_mut(par_ligne).enumerate() {
                let y = (premiere + j) as f32 + 0.5;
                for (i, pixel) in ligne[x0..x1].iter_mut().enumerate() {
                    composer(pixel, l.en(((x0 + i) as f32 + 0.5, y)));
                }
            }
        });
    }
}

/// Source par-dessus, prémultipliée : ce que fait la carte graphique.
fn composer(pixel: &mut [u8; 4], source: [f32; 4]) {
    let reste = 1.0 - source[3];
    for (octet, s) in pixel.iter_mut().zip(source) {
        *octet = (s * 255.0 + f32::from(*octet) * reste + 0.5) as u8;
    }
}
