//! Les épreuves de la couleur choisie en encre (fiche 683).

use super::*;
use crate::theme::DOMAIN_PALETTE;
use glucose_core::couleur::{
    contraste, encre, Oklch, CONTRASTE_DE_LECTURE, DIFFERENCE_A_PEINE_VISIBLE,
};

/// Glucose, la feuille blanche, et Glucose vu de l'intérieur d'une membrane sans couleur (le focus en teinte le canevas).
fn les_themes() -> [(&'static str, Theme); 3] {
    let mut focus = Theme::dark();
    focus.bg_canvas = Color::from_rgba8(37, 37, 37, 255);
    [
        ("glucose", Theme::dark()),
        ("papier", Theme::papier()),
        ("focus", focus),
    ]
}

fn teinte(hex: &str) -> Rgb {
    crate::renderer::parse_hex_rgb(hex).expect("une teinte du nuancier")
}

/// **Les huit teintes du nuancier se distinguent encore**, deux à deux, une fois lisibles : au moins deux fois la plus petite
/// différence que l'œil voit.
#[test]
fn encre_683_les_teintes_du_nuancier_se_distinguent_encore() {
    for (nom, theme) in les_themes() {
        let fonds = fonds_du(&theme);
        let encres = DOMAIN_PALETTE.map(|h| Oklch::des_octets(encre(teinte(h), &fonds)));
        for (i, a) in encres.iter().enumerate() {
            for (j, b) in encres.iter().enumerate().skip(i + 1) {
                let ecart = a.distance(*b);
                assert!(
                    ecart > 2.0 * DIFFERENCE_A_PEINE_VISIBLE,
                    "{nom} : {} et {} se confondent ({ecart})",
                    DOMAIN_PALETTE[i],
                    DOMAIN_PALETTE[j]
                );
            }
        }
    }
}

/// **Une encre se lit dans une membrane de n'importe quelle couleur**, à 7 pour 1 : les deux tons extrêmes bornent tous les autres.
#[test]
fn encre_683_elle_se_lit_dans_toutes_les_membranes() {
    let pas = || (0..=5u8).map(|i| i * 51);
    for (nom, theme) in les_themes() {
        let (c, fonds) = (theme.bg_canvas, fonds_du(&theme));
        let encres = DOMAIN_PALETTE.map(|h| encre(teinte(h), &fonds));
        for (r, g, b) in pas().flat_map(|r| pas().flat_map(move |g| pas().map(move |b| (r, g, b))))
        {
            let membrane = [r, g, b].map(|v| f32::from(v) / 255.0);
            let ton = ton_du_corps([c.red(), c.green(), c.blue()], membrane);
            let ton = ton.map(|v| (v * 255.0).round() as u8);
            for e in encres {
                let lu = contraste(e, (ton[0], ton[1], ton[2]));
                assert!(
                    lu >= CONTRASTE_DE_LECTURE,
                    "{nom} : {e:?} sur {ton:?} : {lu}"
                );
            }
        }
    }
}
