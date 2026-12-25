//! **Les noms des fichiers qu'un navigateur promet** (`FileGroupDescriptorW`) : un nombre, puis autant de fiches. Le nombre
//! vient de l'application source : il ne se croit pas, seules les fiches qui tiennent dans le bloc se lisent. Avant, un
//! nombre faux faisait lire Glucose hors de ce bloc. Leurs contenus, tous ensemble, tiennent dans une seule borne.

use super::moisson::{est_une_annexe, place_apres, Recu};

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

/// **Demande chaque fichier promis**, par son rang et dans la place qui reste ([`place_apres`]) ; ceux qui ne viennent pas,
/// ou n'y tiennent pas, se comptent.
pub fn demander(
    noms: &[String],
    mut octets: impl FnMut(usize, usize) -> Option<Vec<u8>>,
) -> (Vec<Recu>, usize) {
    let (mut recus, mut manquent) = (Vec::new(), 0);
    for (rang, nom) in noms.iter().enumerate() {
        if est_une_annexe(nom) {
            continue;
        }
        let place = place_apres(&recus);
        let recu = octets(rang, place).filter(|o| o.len() <= place);
        match recu.and_then(|o| Recu::nouveau(nom, o)) {
            Some(recu) => recus.push(recu),
            None => manquent += 1,
        }
    }
    (recus, manquent)
}

#[cfg(test)]
mod tests {
    use super::super::moisson::OCTETS_MAX;
    use super::*;

    /// 🐞 306 : dix fichiers sous la borne n'en font pas dix fois la borne ; ce qui ne tient plus se compte, et un
    /// petit qui suit tient encore.
    #[test]
    fn bug_306_les_fichiers_promis_partagent_une_seule_borne() {
        let noms = ["a.png", "b.png", "c.png", "d.png"].map(String::from);
        let tailles = [OCTETS_MAX / 2, OCTETS_MAX / 2 - 9, 10, 9];
        let mut places = Vec::new();
        let (recus, manquent) = demander(&noms, |rang, place| {
            places.push(place);
            Some(vec![0; tailles[rang]])
        });
        let recus: Vec<_> = recus.iter().map(|r| r.nom.as_str()).collect();
        assert_eq!(recus, ["a.png", "b.png", "d.png"]);
        assert_eq!(manquent, 1);
        assert_eq!(places, [OCTETS_MAX, OCTETS_MAX - tailles[0], 9, 9]);
    }

    /// Une annexe ne se demande pas ; le rang reste celui que l'application a donné.
    #[test]
    fn bug_306_le_rang_demande_est_celui_du_descripteur() {
        let noms = ["un.png:Zone.Identifier", "deux.png", "trois.png"].map(String::from);
        let mut rangs = Vec::new();
        let (recus, manquent) = demander(&noms, |rang, _| {
            rangs.push(rang);
            (rang == 2).then(|| vec![1])
        });
        assert_eq!((rangs, recus.len(), manquent), (vec![1, 2], 1, 1));
    }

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
