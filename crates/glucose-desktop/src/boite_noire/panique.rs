//! **Le lieu d'une panique, sans la machine qui a compilé** (🐞 157, fiche 391).
//!
//! Le compilateur écrit dans le programme le chemin du fichier source de chaque panique possible.
//! Pour le code de Glucose, il est relatif (`crates/glucose-desktop/src/app.rs`) ; pour une
//! bibliothèque, il est **absolu** : `/home/<nom>/.cargo/registry/src/index.crates.io-…/wgpu-core-25.0.0/src/device.rs`,
//! ou `C:\Users\<nom>\.cargo\…` — le nom du compte de qui a compilé. Celui de la CI ne dit rien ;
//! celui de quelqu'un qui compile Glucose lui-même, si. Seule la bibliothèque et son fichier
//! comptent pour comprendre une panique : le reste ne part pas.

/// **Le chemin d'une panique, coupé à la bibliothèque** : un chemin relatif reste tel quel ; un
/// chemin absolu garde le dossier qui précède son dernier `src`, et la suite
/// (`wgpu-core-25.0.0/src/device.rs`, `core/src/panicking.rs`) ; sans `src`, son seul nom de
/// fichier.
pub fn lieu(fichier: &str) -> &str {
    let separateur = |c: char| c == '/' || c == '\\';
    let absolu = fichier.starts_with(separateur) || fichier.get(1..2) == Some(":");
    if !absolu {
        return fichier;
    }
    let morceaux: Vec<&str> = fichier.split(separateur).collect();
    let garde = match morceaux.iter().rposition(|m| *m == "src") {
        Some(k) if k > 0 => k - 1,
        _ => morceaux.len() - 1,
    };
    // Chaque séparateur est un octet : le début du morceau gardé se compte.
    let debut: usize = morceaux[..garde].iter().map(|m| m.len() + 1).sum();
    &fichier[debut..]
}

#[cfg(test)]
mod tests {
    use super::lieu;

    /// **🐞 157** : aucun chemin de la machine qui a compilé ne part.
    #[test]
    fn test_bug_157_le_lieu_d_une_panique_ne_dit_pas_la_machine() {
        let cas = [
            ("crates/glucose-desktop/src/app.rs", "crates/glucose-desktop/src/app.rs"),
            ("crates\\glucose-desktop\\src\\app.rs", "crates\\glucose-desktop\\src\\app.rs"),
            (
                "/home/jean/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/wgpu-core-25.0.0/src/device/mod.rs",
                "wgpu-core-25.0.0/src/device/mod.rs",
            ),
            (
                "C:\\Users\\Jean Dupont\\.cargo\\registry\\src\\index.crates.io-1949cf8c6b5b557f\\winit-0.30.0\\src\\lib.rs",
                "winit-0.30.0\\src\\lib.rs",
            ),
            ("/rustc/90b35a6239c3d8bdabc530a6a0816f7ff89a0aaf/library/core/src/panicking.rs", "core/src/panicking.rs"),
            ("/home/jean/glucose/build.rs", "build.rs"),
        ];
        for (chemin, attendu) in cas {
            assert_eq!(lieu(chemin), attendu, "{chemin}");
            for mot in ["jean", "Jean", "home", "Users", "registry"] {
                assert!(!lieu(chemin).contains(mot), "{chemin} → {}", lieu(chemin));
            }
        }
    }

    /// La ligne du journal passe par là : ce qui part est le lieu coupé.
    #[test]
    fn test_bug_157_la_ligne_d_une_panique_ne_dit_pas_la_machine() {
        let chemin = "/home/jean/.cargo/registry/src/index.crates.io-1/ab-1.0.0/src/lib.rs";
        let ligne = crate::boite_noire::enregistrement::ligne_de_panique(1, chemin, 7, true);
        assert!(
            ligne.contains("\"fichier\":\"ab-1.0.0/src/lib.rs\""),
            "{ligne}"
        );
        assert!(!ligne.contains("jean"), "{ligne}");
    }
}
