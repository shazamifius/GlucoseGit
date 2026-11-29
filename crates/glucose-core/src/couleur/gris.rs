//! **Le gris de même clarté** (fiche 215) : ce qu'une image montrée en niveaux de gris fait de
//! chaque pixel.
//!
//! La luminance relative `Y = 0,2126 R + 0,7152 G + 0,0722 B`, en lumière linéaire (les
//! primaires de sRGB, IEC 61966-2-1), réencodée : un gris de même `Y` a le même L* de CIELAB —
//! la clarté qu'un peintre juge quand il regarde ses valeurs. La formule de PureRef,
//! `(11r + 16g + 5b) / 32` sur les valeurs encodées, assombrit les bleus et éclaircit les verts.
//! C'est aussi ce que fait un `feColorMatrix type="saturate" values="0"` de SVG, qui travaille
//! en `linearRGB` : l'export dit la même loi. Le nuanceur des photos la transcrit.

use std::sync::OnceLock;

/// Les canaux encodés, ramenés à la lumière : une table de 256.
fn lumieres() -> &'static [f32; 256] {
    static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
    TABLE.get_or_init(|| std::array::from_fn(|i| super::lineaire(i as f64 / 255.0) as f32))
}

/// Une lumière de `0..=1` réencodée en sRGB, au plus proche (IEC 61966-2-1).
fn encoder(y: f32) -> f32 {
    let y = y.clamp(0.0, 1.0);
    if y <= 0.003_130_8 {
        12.92 * y
    } else {
        1.055 * y.powf(1.0 / 2.4) - 0.055
    }
}

/// Les lumières de `0..=1` en 4 096 pas, réencodées : la table du retour, assez fine pour qu'aucun
/// des 256 gris ne manque (le premier pas encodé vaut 0,0126, la moitié d'un niveau à 8 bits).
fn encodages() -> &'static [u8; 4096] {
    static TABLE: OnceLock<[u8; 4096]> = OnceLock::new();
    TABLE
        .get_or_init(|| std::array::from_fn(|i| (encoder(i as f32 / 4095.0) * 255.0).round() as u8))
}

/// **Le gris de même clarté d'un pixel prémultiplié** `[r, g, b, a]` : déprémultiplié, grisé,
/// reprémultiplié ; l'alpha ne change pas.
pub fn gris([r, g, b, a]: [u8; 4]) -> [u8; 4] {
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let l = lumieres();
    // Déprémultiplier : le canal encodé de la couleur, avant son alpha.
    let canal = |c: u8| {
        if a == 255 {
            c
        } else {
            ((u32::from(c) * 255 + u32::from(a) / 2) / u32::from(a)).min(255) as u8
        }
    };
    let y = 0.2126 * l[canal(r) as usize]
        + 0.7152 * l[canal(g) as usize]
        + 0.0722 * l[canal(b) as usize];
    let v = encodages()[(y * 4095.0).round().clamp(0.0, 4095.0) as usize];
    let v = ((u32::from(v) * u32::from(a) + 127) / 255) as u8;
    [v, v, v, a]
}

#[cfg(test)]
mod tests {
    use super::gris;

    /// Le blanc, le noir et chaque gris restent eux-mêmes ; les primaires prennent leur clarté :
    /// le vert le plus clair, le bleu le plus sombre ; l'alpha ne change pas, et un pixel à moitié
    /// transparent est le gris de sa couleur, à moitié.
    #[test]
    fn gris_215_la_meme_clarte() {
        for v in 0..=255u8 {
            assert_eq!(gris([v, v, v, 255]), [v, v, v, 255], "le gris {v}");
        }
        // Y du rouge 0,2126 → 127,1 encodé ; du vert 0,7152 → 219,9 ; du bleu 0,0722 → 76,0.
        assert_eq!(gris([255, 0, 0, 255]), [127, 127, 127, 255]);
        assert_eq!(gris([0, 255, 0, 255]), [220, 220, 220, 255]);
        assert_eq!(gris([0, 0, 255, 255]), [76, 76, 76, 255]);
        assert_eq!(
            gris([0, 128, 0, 128]),
            [110, 110, 110, 128],
            "le vert, à moitié"
        );
        assert_eq!(gris([9, 9, 9, 0]), [0, 0, 0, 0]);
    }
}
