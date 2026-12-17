//! **Les couleurs que le document écrit en texte** (`#rgb`, `#rrggbb`, `#rrggbbaa`) : les lire, ou dire qu'on ne
//! peut pas. Extrait du moteur de rendu (fiche 104), qui n'a pas à savoir comment une couleur s'écrit.

/// Décode une couleur écrite (`#rgb`, `#rrggbb`, `#rrggbbaa`, sans son opacité) ; `None` sinon.
///
/// Le document range ses couleurs en texte, et un texte peut être faux : l'appelant décide
/// alors de la couleur de repli — en général un jeton du thème — plutôt que d'en recevoir une
/// choisie ici.
pub(crate) fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    glucose_core::couleur::ecrite::lire(hex).map(|[r, g, b, _]| (r, g, b))
}

/// [`parse_hex_rgb`], avec une couleur de repli.
pub(crate) fn parse_hex_color(
    hex: &str,
    default_r: u8,
    default_g: u8,
    default_b: u8,
) -> (u8, u8, u8) {
    parse_hex_rgb(hex).unwrap_or((default_r, default_g, default_b))
}

#[cfg(test)]
mod tests {
    /// Le dessin lit ce que le thème et les gabarits lisent (fiche 403 § 1 point 2) : un
    /// `#rrggbbaa` donne sa teinte, au lieu du repli.
    #[test]
    fn test_403_le_dessin_lit_les_trois_ecritures() {
        assert_eq!(super::parse_hex_rgb("#abc"), Some((0xaa, 0xbb, 0xcc)));
        assert_eq!(super::parse_hex_rgb("#a1b2c380"), Some((0xa1, 0xb2, 0xc3)));
        assert_eq!(super::parse_hex_rgb("##abc"), None);
    }
}
