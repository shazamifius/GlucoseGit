//! Le réglage de l'administrateur sous Windows : les valeurs de [`super::SOURCE`], que la stratégie de groupe et Intune
//! savent écrire, et que seul un administrateur change.
//!
//! Chaque valeur est une chaîne, rendue comme une ligne du fichier de Linux : le même lecteur juge les deux. Une clé
//! vide ne règle rien : la stratégie de groupe laisse la clé derrière elle quand on retire ses valeurs.

use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    ERROR_FILE_NOT_FOUND, ERROR_NO_MORE_ITEMS, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS,
};
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE,
    KEY_WOW64_64KEY, REG_SZ,
};

/// La clé, fermée quand elle s'en va.
struct Cle(HKEY);

impl Drop for Cle {
    fn drop(&mut self) {
        // SAFETY : une clé que `RegOpenKeyExW` a ouverte, fermée une seule fois.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Les valeurs de la clé, une par ligne ; rien quand elle manque ou qu'elle est vide.
pub(super) fn lire() -> Result<Option<String>, String> {
    lire_la_cle(HKEY_LOCAL_MACHINE, w!(r"Software\Policies\Glucose"))
}

fn lire_la_cle(racine: HKEY, chemin: PCWSTR) -> Result<Option<String>, String> {
    let mut cle = HKEY::default();
    // SAFETY : un chemin terminé par un zéro, et une place pour la clé.
    let ouverte = unsafe {
        RegOpenKeyExW(
            racine,
            chemin,
            None,
            KEY_QUERY_VALUE | KEY_WOW64_64KEY,
            &mut cle,
        )
    };
    if ouverte == ERROR_FILE_NOT_FOUND || ouverte == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    ouverte.ok().map_err(|e| e.message())?;
    let cle = Cle(cle);
    let mut lignes = Vec::new();
    while let Some(ligne) = valeur(&cle, lignes.len() as u32)? {
        lignes.push(ligne);
    }
    Ok((!lignes.is_empty()).then(|| lignes.join("\n")))
}

/// La valeur de ce rang, `nom=texte` ; rien après la dernière. Une valeur qui n'est pas une chaîne courte est une faute.
fn valeur(cle: &Cle, rang: u32) -> Result<Option<String>, String> {
    let mut nom = [0u16; 256];
    let mut nom_long = nom.len() as u32;
    let mut octets = [0u8; 256];
    let mut long = octets.len() as u32;
    let mut sorte = 0u32;
    // SAFETY : chaque tampon vit pendant l'appel, avec sa taille.
    let lue = unsafe {
        RegEnumValueW(
            cle.0,
            rang,
            Some(PWSTR(nom.as_mut_ptr())),
            &mut nom_long,
            None,
            Some(&mut sorte),
            Some(octets.as_mut_ptr()),
            Some(&mut long),
        )
    };
    if lue == ERROR_NO_MORE_ITEMS {
        return Ok(None);
    }
    if lue != ERROR_SUCCESS {
        return Err(format!(
            "valeur {} : {}",
            rang + 1,
            lue.to_hresult().message()
        ));
    }
    let nom = String::from_utf16_lossy(&nom[..nom_long as usize]);
    if sorte != REG_SZ.0 {
        return Err(format!("« {nom} » n'est pas une chaîne"));
    }
    let texte: Vec<u16> = octets[..long as usize]
        .as_chunks()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    let texte = String::from_utf16_lossy(&texte);
    Ok(Some(format!("{nom}={}", texte.trim_end_matches('\0'))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plateforme::politique::{Politique, Sortie};
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{
        RegCreateKeyW, RegDeleteTreeW, RegSetValueExW, HKEY_CURRENT_USER, REG_DWORD, REG_VALUE_TYPE,
    };

    /// Une clé d'épreuve, chez l'utilisateur, retirée quand elle s'en va.
    struct Essai(HSTRING);

    impl Drop for Essai {
        fn drop(&mut self) {
            // SAFETY : la clé que cette épreuve a créée, et elle seule.
            let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &self.0) };
        }
    }

    impl Essai {
        fn poser(&self, nom: &str, sorte: REG_VALUE_TYPE, octets: &[u8]) {
            let mut cle = HKEY::default();
            // SAFETY : la clé de cette épreuve ; chaque tampon vit pendant l'appel.
            unsafe {
                RegCreateKeyW(HKEY_CURRENT_USER, &self.0, &mut cle)
                    .ok()
                    .expect("créée");
                let cle = Cle(cle);
                if !nom.is_empty() {
                    RegSetValueExW(cle.0, &HSTRING::from(nom), None, sorte, Some(octets))
                        .ok()
                        .expect("posée");
                }
            }
        }

        fn lue(&self) -> Politique {
            Politique::de(lire_la_cle(HKEY_CURRENT_USER, PCWSTR(self.0.as_ptr())))
        }
    }

    fn chaine(t: &str) -> Vec<u8> {
        t.encode_utf16()
            .chain([0])
            .flat_map(u16::to_le_bytes)
            .collect()
    }

    /// Le vrai registre : absent ou vide, rien n'est coupé ; une chaîne coupe sa sortie ; un nombre, ou une chaîne trop
    /// longue, ferme tout.
    #[test]
    fn test_politique_10_le_registre_se_lit_comme_le_fichier() {
        let essai = Essai(format!(r"Software\Glucose-epreuve-{}", std::process::id()).into());
        assert_eq!(essai.lue(), Politique::default(), "absente");
        essai.poser("", REG_SZ, &[]);
        assert_eq!(essai.lue(), Politique::default(), "vide");
        essai.poser("partage", REG_SZ, &chaine("coupe"));
        essai.poser("journal", REG_SZ, &chaine("coupe"));
        let lue = essai.lue();
        assert!(lue.coupe(Sortie::Partage) && lue.coupe(Sortie::Journal));
        assert!(!lue.coupe(Sortie::Plugins));
        essai.poser("plugins", REG_DWORD, &1u32.to_le_bytes());
        assert!(essai.lue().coupe(Sortie::MisesAJour), "un nombre");
        essai.poser("plugins", REG_SZ, &chaine(&"x".repeat(400)));
        assert!(essai.lue().coupe(Sortie::MisesAJour), "trop longue");
    }
}
