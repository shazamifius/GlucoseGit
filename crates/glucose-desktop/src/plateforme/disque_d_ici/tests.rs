use super::*;

/// 🐞 299 — seule une lettre de lecteur peut être d'ici : aucune écriture d'une autre machine n'en porte une.
#[test]
fn ici_299_une_autre_machine_n_a_pas_de_lettre() {
    for ailleurs in [
        r"\\machine\partage\a.png",
        "//machine/partage/a.png",
        r"\/machine\partage\a.png",
        r"\\?\UNC\machine\partage\a.png",
        "//?/UNC/machine/partage/a.png",
        r"\\.\UNC\machine\partage\a.png",
        r"\\?\C:\a.png",
        r"\??\UNC\machine\partage\a.png",
        "C:a.png",
        r"1:\a.png",
        r"é:\a.png",
        "C:",
        "",
    ] {
        assert_eq!(lettre(Path::new(ailleurs)), None, "{ailleurs}");
    }
    assert_eq!(lettre(Path::new(r"C:\a.png")), Some("C:"));
    assert_eq!(lettre(Path::new("d:/a.png")), Some("d:"));
}

/// Sur tous les systèmes, un chemin écrit pour une autre machine se refuse sans être regardé.
#[test]
fn ici_299_un_chemin_de_reseau_ne_se_regarde_nulle_part() {
    for ailleurs in [r"\\machine\a.png", "//machine/a.png", r"\/machine/a.png"] {
        let pris = si_c_est_ici(Path::new(ailleurs), |_| panic!("regardé : {ailleurs}"));
        assert!(!pris);
    }
    assert!(si_c_est_ici(&std::env::temp_dir(), |_| true));
}

/// Une lettre qui mène où l'on veut, le temps d'une épreuve.
#[cfg(windows)]
pub(crate) struct Lettre(&'static str);

#[cfg(windows)]
impl Lettre {
    pub(crate) fn poser(lettre: &'static str, cible: &str) -> Self {
        use windows::core::HSTRING;
        use windows::Win32::Storage::FileSystem::{DefineDosDeviceW, DDD_RAW_TARGET_PATH};
        let (l, c) = (HSTRING::from(lettre), HSTRING::from(cible));
        // SAFETY: `l` et `c` finissent par un zéro et vivent pendant l'appel ; Windows en garde sa
        // copie.
        unsafe { DefineDosDeviceW(DDD_RAW_TARGET_PATH, &l, &c) }.expect("la lettre");
        Self(lettre)
    }
}

#[cfg(windows)]
impl Drop for Lettre {
    fn drop(&mut self) {
        use windows::core::HSTRING;
        use windows::Win32::Storage::FileSystem::{DefineDosDeviceW, DDD_REMOVE_DEFINITION};
        let l = HSTRING::from(self.0);
        // SAFETY: `l` finit par un zéro et vit pendant l'appel ; sans cible, la lettre est retirée.
        let _ = unsafe { DefineDosDeviceW(DDD_REMOVE_DEFINITION, &l, None) };
    }
}

/// **Une lettre qui mène ailleurs est refusée sans être regardée** : un lecteur réseau, un dossier qui se fait passer pour
/// un disque, une autre machine nommée en toutes lettres.
#[cfg(windows)]
#[test]
fn editeur_234_ce_qui_est_ailleurs_ne_se_regarde_pas() {
    let _reseau = Lettre::poser("Q:", r"\??\UNC\10.255.255.1\partage");
    let _detour = Lettre::poser("R:", r"\??\C:\windows");
    for ailleurs in [
        r"Q:\secret.txt",
        r"R:\win.ini",
        r"\\10.255.255.1\partage\a",
        "//10.255.255.1/partage/a",
    ] {
        let mut regarde = false;
        let pris = si_c_est_ici(Path::new(ailleurs), |_| {
            regarde = true;
            true
        });
        assert!(!pris && !regarde, "{ailleurs}");
    }
    assert!(si_c_est_ici(&std::env::temp_dir(), |_| true));
}
