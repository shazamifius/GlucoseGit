//! **Décoder directement dans la page du niveau natif** (MEMOIRE-3, fiche 66).
//!
//! # Trois copies pleine taille, pour une seule image
//!
//! L'atelier décodait par `image::load_from_memory`, qui rend l'image dans sa couleur
//! d'origine — trois octets par pixel pour une photo JPEG —, puis `to_rgba8` en faisait une
//! seconde copie à quatre octets, que la pyramide recopiait enfin dans ses pages. Pour une photo
//! de cinquante mégapixels, celle d'un moto g54 : 150 et 200 Mo vivants ensemble, puis 200 et
//! 267 — un pic de 467 Mo, et autant de fois que d'ouvriers.
//!
//! # Une seule page
//!
//! Le décodeur écrit sa couleur d'origine au début de la page du niveau natif, `k` octets par
//! pixel ; puis chaque pixel s'étale à quatre octets, prémultiplié, **de la fin vers le début**.
//! Le pixel `i` se lit en `[k·i, k·i + k)` et s'écrit en `[4·i, 4·i + 4)` : tout pixel `j < i`
//! se lit avant `k·(j + 1) ≤ k·i ≤ 4·i`, donc rien de ce qui reste à lire n'est écrasé ; et le
//! pixel lui-même est lu avant d'être écrit. Le pic n'est plus que la pyramide, et ce que le
//! décodeur garde pour travailler.
//!
//! # Seize bits, sans le chemin d'`image`
//!
//! Un PNG de seize bits par canal ne tient pas dans sa page : six ou huit octets par pixel pour
//! quatre. Il passait par `DynamicImage::from_decoder`, qui alloue **sans limite** ce que l'en-tête
//! annonce (`decoder_to_vec` d'`image` 0.25 : `vec![0; total]`) — et une allocation refusée, en
//! Rust, arrête net le processus. Le fuzz l'a trouvé le 17/12 (fiche 393) : une vraie PNG de
//! 2,8 Ko, son en-tête changé, annonçait 246 To ; Glucose serait tombé à chaque ouverture du
//! document qui la tient. Désormais le décodeur écrit dans un tampon **demandé au système**
//! (`try_reserve_exact`, refusé proprement), à côté de la page ; chaque pixel y est ramené à huit
//! bits comme `image` le fait (`(c + 128) / 257`), prémultiplié, dans la page. Un seul chemin pour
//! toutes les couleurs que Glucose lit ; les mêmes octets qu'avant, au bit près.

use super::{Niveau, Pyramide};
use image::metadata::Orientation;
use image::{ColorType, ImageDecoder};

impl Pyramide {
    /// **Comment le décodeur écrit un pixel de cette couleur** : ses canaux, et les octets de
    /// chacun — gris, gris et alpha, RGB, RGBA, sur huit ou seize bits. Les autres (les flottants,
    /// qu'aucun format lu par Glucose ne donne) : `None`.
    pub fn forme_du_pixel(couleur: ColorType) -> Option<(usize, usize)> {
        match couleur {
            ColorType::L8 => Some((1, 1)),
            ColorType::La8 => Some((2, 1)),
            ColorType::Rgb8 => Some((3, 1)),
            ColorType::Rgba8 => Some((4, 1)),
            ColorType::L16 => Some((1, 2)),
            ColorType::La16 => Some((2, 2)),
            ColorType::Rgb16 => Some((3, 2)),
            ColorType::Rgba16 => Some((4, 2)),
            _ => None,
        }
    }

    /// **Une image décodée dans la page de son niveau natif**, sans autre copie pleine taille
    /// sur huit bits ; sur seize, avec un tampon brut demandé au système.
    ///
    /// `None` quand le système refuse la place, quand le décodeur échoue, ou pour une couleur que
    /// Glucose ne lit pas ([`Self::forme_du_pixel`]). Le niveau natif se tourne comme la photo le
    /// demande (EXIF-1, fiche 165) avant que la pyramide se bâtisse.
    pub fn depuis_le_decodeur(mut decodeur: impl ImageDecoder) -> Option<Self> {
        let orientation = decodeur.orientation().unwrap_or(Orientation::NoTransforms);
        let (canaux, taille) = Self::forme_du_pixel(decodeur.color_type())?;
        let (largeur, hauteur) = decodeur.dimensions();
        let pixels = (largeur as usize).checked_mul(hauteur as usize)?;
        // Sur seize bits, le tampon brut se demande le premier : c'est le plus grand (six ou huit
        // octets par pixel, quatre pour la page).
        let mut brut = Vec::new();
        if taille > 1 {
            let octets = pixels.checked_mul(canaux * taille)?;
            brut.try_reserve_exact(octets).ok()?;
            brut.resize(octets, 0);
        }
        let mut niveau = Niveau::vide(largeur, hauteur)?;
        let page = niveau.octets_mut()?;
        if taille == 1 {
            decodeur.read_image(page.get_mut(..pixels * canaux)?).ok()?;
            etaler(page, pixels, canaux);
        } else {
            decodeur.read_image(&mut brut).ok()?;
            ramener(&brut, page, canaux);
        }
        Some(Self::batir(niveau.oriente(orientation)?)?.tournee_par(orientation))
    }
}

/// **Ramène chaque pixel de seize bits à huit**, prémultiplié, dans la page : `brut` tient
/// `canaux` canaux de deux octets par pixel, dans l'ordre de la machine (`read_image`).
pub(super) fn ramener(brut: &[u8], page: &mut [u8], canaux: usize) {
    let huit = |o: &[u8]| ((u32::from(u16::from_ne_bytes([o[0], o[1]])) + 128) / 257) as u8;
    for (pixel, sortie) in brut
        .chunks_exact(canaux * 2)
        .zip(page.as_chunks_mut::<4>().0)
    {
        let c = |i: usize| huit(&pixel[i * 2..i * 2 + 2]);
        let px = match canaux {
            1 => [c(0), c(0), c(0), 255],
            2 => [c(0), c(0), c(0), c(1)],
            3 => [c(0), c(1), c(2), 255],
            _ => [c(0), c(1), c(2), c(3)],
        };
        super::pixels::premultiplier(&px, sortie);
    }
}

/// **Étale `pixels` pixels de `k` octets en RGBA prémultiplié, sur place, de la fin vers le
/// début** — la loi du module.
fn etaler(page: &mut [u8], pixels: usize, k: usize) {
    let lire = |page: &[u8], s: usize| -> [u8; 4] {
        match k {
            1 => [page[s], page[s], page[s], 255],
            2 => [page[s], page[s], page[s], page[s + 1]],
            3 => [page[s], page[s + 1], page[s + 2], 255],
            _ => [page[s], page[s + 1], page[s + 2], page[s + 3]],
        }
    };
    for i in (0..pixels).rev() {
        let px = lire(page, i * k);
        // La loi de la pyramide, une seule (`premultiplier`), appelée pour un pixel.
        super::pixels::premultiplier(&px, &mut page[i * 4..i * 4 + 4]);
    }
}

#[cfg(test)]
mod tests;
