//! **`glucose.exe` dit son nom et sa version** : l'onglet « Détails » de ses propriétés, le gestionnaire des tâches, et
//! ceux qui signent un programme les lisent dans le fichier lui-même.
//!
//! Seul le programme de Windows en porte ; ailleurs, ce script ne fait rien.

#[path = "build/ressource_windows.rs"]
mod ressource_windows;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build/ressource_windows.rs");
    let var = |nom: &str| std::env::var(nom).unwrap_or_default();
    // L'éditeur de liens de Microsoft prend un `.res` tel quel ; celui de GNU, qui ne sert qu'aux épreuves, non.
    if var("CARGO_CFG_TARGET_OS") != "windows" || var("CARGO_CFG_TARGET_ENV") != "msvc" {
        return;
    }
    let fichier = std::path::Path::new(&var("OUT_DIR")).join("glucose.res");
    let ressource = ressource_windows::fichier_res(&var("CARGO_PKG_VERSION"));
    std::fs::write(&fichier, ressource).expect("la ressource de version s'écrit");
    println!("cargo:rustc-link-arg-bins={}", fichier.display());
    // L'éditeur de liens écrit l'heure dans l'en-tête ; `/Brepro` y met l'empreinte du programme, et le même code
    // donne le même fichier.
    println!("cargo:rustc-link-arg-bins=/Brepro");
    // Les bibliothèques liées sont celles de Windows : elles se prennent dans son dossier (`0x800`, System32).
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
}
