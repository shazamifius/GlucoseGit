use super::*;
use windows::Win32::Storage::FileSystem::{
    DefineDosDeviceW, DDD_RAW_TARGET_PATH, DDD_REMOVE_DEFINITION,
};

/// Une lettre qui mène où l'on veut, le temps d'une épreuve.
struct Lettre(&'static str);

impl Lettre {
    fn poser(lettre: &'static str, cible: &str) -> Self {
        let (l, c) = (HSTRING::from(lettre), HSTRING::from(cible));
        // SAFETY: `l` et `c` finissent par un zéro et vivent pendant l'appel ; Windows en garde sa
        // copie.
        unsafe { DefineDosDeviceW(DDD_RAW_TARGET_PATH, &l, &c) }.expect("la lettre");
        Self(lettre)
    }
}

impl Drop for Lettre {
    fn drop(&mut self) {
        let l = HSTRING::from(self.0);
        // SAFETY: `l` finit par un zéro et vit pendant l'appel ; sans cible, la lettre est retirée.
        let _ = unsafe { DefineDosDeviceW(DDD_REMOVE_DEFINITION, &l, None) };
    }
}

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

/// **Une lettre qui mène ailleurs est refusée sans être regardée** : un lecteur réseau, un dossier qui se fait passer pour
/// un disque, une autre machine nommée en toutes lettres.
#[test]
fn editeur_234_ce_qui_est_ailleurs_ne_se_regarde_pas() {
    let _reseau = Lettre::poser("Q:", r"\??\UNC\10.255.255.1\partage");
    let _detour = Lettre::poser("R:", r"\??\C:\windows");
    for ailleurs in [r"Q:\secret.txt", r"R:\win.ini", r"\\10.255.255.1\partage\a"] {
        let mut regarde = false;
        let pris = si_c_est_ici(Path::new(ailleurs), |_| {
            regarde = true;
            true
        });
        assert!(!pris && !regarde, "{ailleurs}");
    }
    assert!(si_c_est_ici(&std::env::temp_dir(), |_| true));
}
