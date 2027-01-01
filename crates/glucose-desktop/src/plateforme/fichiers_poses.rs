//! **Les chemins d'un `CF_HDROP`** : les vrais fichiers qu'une autre application glisse ou copie sous Windows. Un en-tête, qui
//! dit où la liste commence et comment elle s'écrit, puis les chemins, chacun fini par un zéro, et un zéro de plus.
//!
//! L'en-tête vient de l'autre application. `DragQueryFileW` le croit : un début faux, ou une liste sans son dernier zéro, le
//! faisait lire hors du bloc (🐞 303). Ici, rien ne se lit que le bloc ne porte.

/// `DROPFILES`, avant les chemins : le début de la liste, un point, deux drapeaux.
const DEBUT: usize = 0;
const LARGE: usize = 4 + 8 + 4;

/// Un chemin, tel que l'application l'a écrit.
#[derive(Debug, PartialEq, Eq)]
pub enum Chemin {
    Large(Vec<u16>),
    /// Dans la page de code de ce Windows, comme les très vieilles applications.
    Ancien(Vec<u8>),
}

fn entier(bloc: &[u8], ou: usize) -> Option<u32> {
    bloc.get(ou..)?
        .first_chunk::<4>()
        .map(|o| u32::from_le_bytes(*o))
}

/// Les chemins, dans l'ordre ; le premier vide finit la liste, comme la fin du bloc. Un chemin que le bloc coupe n'en est pas un.
pub fn lire(bloc: &[u8]) -> Vec<Chemin> {
    let liste = (entier(bloc, DEBUT)).and_then(|d| bloc.get(usize::try_from(d).ok()?..));
    let (Some(liste), Some(large)) = (liste, entier(bloc, LARGE)) else {
        return Vec::new();
    };
    match large {
        0 => decouper(liste)
            .map(|c| Chemin::Ancien(c.to_vec()))
            .collect(),
        _ => {
            let (unites, _) = liste.as_chunks::<2>();
            let unites: Vec<u16> = unites.iter().map(|u| u16::from_le_bytes(*u)).collect();
            decouper(&unites)
                .map(|c| Chemin::Large(c.to_vec()))
                .collect()
        }
    }
}

fn decouper<T: Copy + Default + PartialEq>(liste: &[T]) -> impl Iterator<Item = &[T]> {
    let mut reste = liste;
    std::iter::from_fn(move || {
        let fin = reste.iter().position(|u| *u == T::default())?;
        let (chemin, suite) = reste.split_at(fin);
        reste = &suite[1..];
        (!chemin.is_empty()).then_some(chemin)
    })
}

/// Les chemins de ce bloc, tels qu'une autre application les a écrits.
#[cfg(windows)]
pub fn chemins(bloc: &[u8]) -> Vec<super::disque_d_ici::CheminDAutrui> {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::Globalization::{
        MultiByteToWideChar, CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS,
    };
    let elargir = |ancien: &[u8]| {
        // Jamais plus d'unités que d'octets, dans aucune page de code de Windows.
        let mut large = vec![0u16; ancien.len()];
        // SAFETY: les deux tampons portent leur longueur, et vivent jusqu'au retour.
        let n = unsafe {
            MultiByteToWideChar(
                CP_ACP,
                MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0),
                ancien,
                Some(&mut large),
            )
        };
        large.truncate(usize::try_from(n).unwrap_or(0));
        large
    };
    (lire(bloc).into_iter())
        .map(|c| match c {
            Chemin::Large(l) => l,
            Chemin::Ancien(a) => elargir(&a),
        })
        .filter(|l| !l.is_empty())
        .map(|l| std::path::PathBuf::from(std::ffi::OsString::from_wide(&l)).into())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bloc(debut: u32, large: bool, liste: &[u8]) -> Vec<u8> {
        let mut o = debut.to_le_bytes().to_vec();
        o.resize(LARGE, 0);
        o.extend(u32::from(large).to_le_bytes());
        o.extend(liste);
        o
    }

    fn unites(texte: &str) -> Vec<u8> {
        texte.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    fn large(texte: &str) -> Chemin {
        Chemin::Large(texte.encode_utf16().collect())
    }

    #[test]
    fn poses_303_les_chemins_se_lisent_dans_l_ordre() {
        let liste = unites("C:\\é.png\0D:\\b.txt\0\0reste\0");
        let lus = [large("C:\\é.png"), large("D:\\b.txt")];
        assert_eq!(lire(&bloc(20, true, &liste)), lus);
        // Le début est celui que l'en-tête dit, même impair.
        let decale = [&b"..."[..], &liste].concat();
        assert_eq!(lire(&bloc(23, true, &decale)), lus);
        let ancien = [Chemin::Ancien(b"C:\\a.png".to_vec())];
        assert_eq!(lire(&bloc(20, false, b"C:\\a.png\0\0D:\\b\0")), ancien);
    }

    /// Un début hors du bloc, une liste sans fin, un en-tête coupé : rien ne se lit au-delà.
    #[test]
    fn poses_303_rien_ne_se_lit_hors_du_bloc() {
        let liste = unites("C:\\a.png\0C:\\sans-fin");
        for debut in [1000, u32::MAX, u32::MAX - 19] {
            assert!(lire(&bloc(debut, true, &liste)).is_empty(), "{debut}");
        }
        assert_eq!(lire(&bloc(20, true, &liste)), [large("C:\\a.png")]);
        assert!(lire(&bloc(20, true, &[])).is_empty());
        assert!(lire(&[20, 0, 0, 0, 0, 0]).is_empty());
        assert!(lire(&[]).is_empty());
    }
}
