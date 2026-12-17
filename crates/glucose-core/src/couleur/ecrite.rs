//! **Une couleur écrite en texte** (fiche 403 § 1 point 2) : la seule lecture de Glucose.
//!
//! Six endroits lisaient chacun à sa façon : le dessin et le focus d'une membrane prenaient `#rgb`,
//! les gabarits le rendaient gris, le thème le refusait mais seul lisait `#rrggbbaa`. Et le focus
//! découpait le texte par octets : un caractère non ASCII au mauvais endroit (`#é1`) fermait
//! Glucose. Une couleur ne se lit plus qu'ici ; l'appelant choisit son repli.

/// `#rgb`, `#rrggbb` ou `#rrggbbaa` (le `#` peut manquer, les blancs autour sont ignorés), en
/// `[rouge, vert, bleu, opacité]` ; `None` pour tout autre texte. L'opacité vaut 255 quand elle
/// n'est pas écrite.
pub fn lire(texte: &str) -> Option<[u8; 4]> {
    let texte = texte.trim();
    let chiffres = texte.strip_prefix('#').unwrap_or(texte);
    if !chiffres.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    // Tout est ASCII désormais : chaque octet est un chiffre, chaque découpe tombe juste.
    let octet = |i: usize| u8::from_str_radix(&chiffres[i..i + 2], 16).ok();
    let court = |i: usize| {
        u8::from_str_radix(&chiffres[i..=i], 16)
            .ok()
            .map(|v| v * 17)
    };
    match chiffres.len() {
        3 => Some([court(0)?, court(1)?, court(2)?, 255]),
        6 => Some([octet(0)?, octet(2)?, octet(4)?, 255]),
        8 => Some([octet(0)?, octet(2)?, octet(4)?, octet(6)?]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::lire;

    #[test]
    fn les_trois_ecritures_se_lisent() {
        assert_eq!(lire("#abc"), Some([0xaa, 0xbb, 0xcc, 255]));
        assert_eq!(lire("#a1b2c3"), Some([0xa1, 0xb2, 0xc3, 255]));
        assert_eq!(lire("#a1b2c380"), Some([0xa1, 0xb2, 0xc3, 0x80]));
        assert_eq!(lire(" A1B2C3 "), Some([0xa1, 0xb2, 0xc3, 255]));
    }

    #[test]
    fn un_texte_faux_ne_se_devine_pas() {
        for faux in [
            "", "#", "##abc", "#abcd", "#12345g", "#+12345", "rouge", "#a1b2c3d",
        ] {
            assert_eq!(lire(faux), None, "{faux:?}");
        }
    }

    /// Le focus d'une membrane découpait par octets : `#é1` (trois octets) tombait au milieu de
    /// « é », et Glucose fermait. Une couleur vient d'un document, d'un canevas partagé.
    #[test]
    fn un_caractere_non_ascii_ne_ferme_pas_glucose() {
        for faux in ["#é1", "é1", "#aébcd", "#ééé", "#a1b2cé", "#🎨🎨"] {
            assert_eq!(lire(faux), None, "{faux:?}");
        }
    }
}
