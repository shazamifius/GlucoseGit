use super::*;

fn fichier(nom: &str, contenu: &str) -> PathBuf {
    let ici = std::env::temp_dir().join(format!("glucose-234-{}-{nom}", std::process::id()));
    std::fs::write(&ici, contenu).unwrap();
    ici
}

/// Le vrai fichier se reconnaît à son contenu, sur un disque d'ici.
#[test]
fn editeur_234_le_vrai_fichier_se_reconnait() {
    let vrai = fichier("vrai.txt", "fn main() {}");
    assert!(est_celui_ci(&vrai, b"fn main() {}"));
    assert!(!est_celui_ci(&vrai, b"fn main() { }"));
    std::fs::remove_file(&vrai).unwrap();
}
