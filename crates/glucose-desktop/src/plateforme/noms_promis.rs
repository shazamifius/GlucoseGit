//! **Les noms des fichiers qu'un navigateur promet** (`FileGroupDescriptorW`) : un nombre, puis autant de fiches. Le nombre
//! vient de l'application source : il ne se croit pas, seules les fiches qui tiennent dans le bloc se lisent. Avant, un
//! nombre faux faisait lire Glucose hors de ce bloc.

/// Une fiche (`FILEDESCRIPTORW`, compactée), et où son nom commence : drapeaux, classe, taille, place, attributs, trois
/// dates et le poids viennent avant lui.
const FICHE: usize = NOM + 2 * 260;
const NOM: usize = 4 + 16 + 8 + 8 + 4 + 3 * 8 + 8;

/// Les noms, dans l'ordre des rangs où leurs octets se demandent.
pub fn lire(bloc: &[u8]) -> Vec<String> {
    let Some((combien, fiches)) = bloc.split_first_chunk::<4>() else {
        return Vec::new();
    };
    let (fiches, _) = fiches.as_chunks::<FICHE>();
    (fiches.iter())
        .take(u32::from_le_bytes(*combien) as usize)
        .map(|fiche| {
            let (nom, _) = fiche[NOM..].as_chunks::<2>();
            let nom = nom.iter().map(|u| u16::from_le_bytes(*u));
            let nom: Vec<u16> = nom.take_while(|u| *u != 0).collect();
            String::from_utf16_lossy(&nom)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bloc(annonce: u32, noms: &[&str]) -> Vec<u8> {
        let mut o = annonce.to_le_bytes().to_vec();
        for nom in noms {
            let debut = o.len();
            o.resize(debut + FICHE, 0);
            for (i, u) in nom.encode_utf16().enumerate() {
                o[debut + NOM + 2 * i..][..2].copy_from_slice(&u.to_le_bytes());
            }
        }
        o
    }

    #[test]
    fn noms_promis_se_lisent_dans_l_ordre() {
        assert_eq!(
            FICHE, 592,
            "la taille que Windows donne à `FILEDESCRIPTORW`"
        );
        let long = "é".repeat(260);
        let b = bloc(3, &["un.png", "déjà.jpg", &long]);
        assert_eq!(lire(&b), ["un.png", "déjà.jpg", &long]);
    }

    /// Un nombre plus grand que le bloc, un bloc coupé au milieu d'une fiche, un bloc trop court pour son nombre.
    #[test]
    fn noms_promis_ne_sortent_pas_du_bloc() {
        assert_eq!(lire(&bloc(u32::MAX, &["un.png"])), ["un.png"]);
        let coupe = bloc(2, &["un.png", "deux.png"]);
        assert_eq!(lire(&coupe[..coupe.len() - 1]), ["un.png"]);
        assert!(lire(&[1, 0, 0]).is_empty());
        // Windows arrondit un bloc : ce qui suit les fiches annoncées n'en est pas une.
        assert_eq!(lire(&bloc(1, &["un.png", "reste"])), ["un.png"]);
    }
}
