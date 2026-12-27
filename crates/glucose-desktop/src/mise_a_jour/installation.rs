//! **Comment ce programme est installé**, et donc comment il se remplace (fiche 48).
//!
//! L'updater de Glucose Tauri connaît quatre formes, et les nomme dans `latest.json` : l'installeur
//! NSIS sous Windows ; sous Linux l'AppImage, le paquet `.deb` et le paquet `.rpm`. Glucose Rust
//! les reprend, avec leurs noms — une bascule sans couture, et un seul fichier des versions.
//!
//! * **NSIS** : l'installeur se lance quand Glucose se ferme, et attend qu'il le soit. Un Glucose
//!   posé par lui se reconnaît au désinstalleur qu'il écrit à côté de `glucose.exe`.
//! * **AppImage** : le fichier lui-même, reconnu par la variable `APPIMAGE` que son lanceur pose,
//!   est remplacé d'un bloc — exécutable avant de prendre sa place.
//! * **`.deb`, `.rpm`** : l'exécutable appartient à un paquet du système (`dpkg-query -S`,
//!   `rpm -qf`) ; le nouveau paquet s'installe par `pkexec`, qui relance ce Glucose en poseur :
//!   l'administrateur revérifie ce qu'il pose ([`super::paquet`], 🐞 158).
//! * **APK** (fiche 58, MAJ-ANDROID-1) : sous Android, toute installation est un APK, et
//!   « poser » l'APK, c'est le **confier à l'installeur du système**
//!   ([`crate::plateforme::installation`]) — qui remplace Glucose lui-même. Rien à relancer.
//!
//! * **Mac** : l'application, un dossier, échangée d'un bloc avec la suivante ([`super::application_mac`]).
//!
//! Un Glucose installé autrement — par NixOS, qui le met à jour lui-même ; lancé par `cargo run`
//! — n'a pas d'installation : il ne se propose aucune mise à jour qu'il ne saurait pas poser.

use super::application_mac;
use std::path::{Path, PathBuf};

/// Le désinstalleur que l'installeur Windows écrit à côté de `glucose.exe`.
pub const DESINSTALLEUR: &str = "uninstall.exe";

/// Comment ce programme est installé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installation {
    /// Windows : l'installeur NSIS.
    Nsis,
    /// Linux : ce fichier AppImage.
    AppImage(PathBuf),
    /// Linux : un paquet Debian ; l'exécutable à relancer.
    Deb(PathBuf),
    /// Linux : un paquet RPM ; l'exécutable à relancer.
    Rpm(PathBuf),
    /// Android : un APK, que le système installe à la place de Glucose.
    Apk,
    /// Mac : cette application.
    Mac(PathBuf),
    /// Dans le magasin de Nix, une version publiée (fiche 530) : Glucose y dit la suivante, et Nix
    /// seul la pose.
    Nix,
}

/// Ce que lit la personne qui ouvre Glucose depuis Téléchargements, sur un Mac.
pub const GLISSE_MOI: &str =
    "Glisse Glucose dans le dossier Applications, puis ouvre-le de là : il se mettra à jour tout \
                              seul. Ton travail te suit.";

/// Où Nix range tout ce qu'il pose.
const MAGASIN_DE_NIX: &str = "/nix/store";

/// **Un Glucose qui ne se remplace pas lui-même** : qui le met à jour, dit dans ses réglages (🐞 257). Ils
/// promettaient « une recherche à l'ouverture » à qui n'en a aucune.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ailleurs {
    /// Dans le magasin de Nix.
    Nix,
    /// Sur un Mac, ouverte sans avoir été rangée : le système la lance d'une copie.
    PasRangee,
    /// Une construction de travail, un système sans installeur.
    Autre,
}

impl Ailleurs {
    /// D'après la place du programme.
    pub fn de(exe: &Path) -> Self {
        match exe.starts_with(MAGASIN_DE_NIX) {
            true => Self::Nix,
            false if application_mac::est_une_copie_du_systeme(exe) => Self::PasRangee,
            false => Self::Autre,
        }
    }

    /// Celui-ci.
    pub fn de_ce_programme() -> Self {
        std::env::current_exe().map_or(Self::Autre, |exe| Self::de(&exe))
    }

    /// Sa ligne dans « Réglages ».
    pub fn en_bref(self) -> &'static str {
        match self {
            Self::Nix => "Mises à jour : par Nix, qui a installé ce Glucose.",
            Self::PasRangee => "Mises à jour : dès que Glucose sera dans Applications.",
            Self::Autre => "Mises à jour : à la main, ce Glucose ne se remplace pas lui-même.",
        }
    }

    /// Sa fenêtre : quoi faire pour avoir la plus neuve.
    pub fn quoi_faire(self) -> &'static str {
        match self {
            Self::Nix => {
                "C'est Nix qui met ce Glucose à jour. Lancé par « nix run », ajoute « --refresh » : \
                 sans lui, Nix peut redonner pendant une heure le code qu'il a déjà pris."
            }
            Self::PasRangee => GLISSE_MOI,
            Self::Autre => {
                "Ce Glucose ne se remplace pas lui-même et ne cherche aucune version : la plus \
                 neuve se prend sur sa page GitHub."
            }
        }
    }
}

impl Installation {
    /// **L'installation de ce programme**, ou rien s'il ne sait pas se remplacer.
    pub fn de_ce_programme() -> Option<Self> {
        if cfg!(target_os = "android") {
            return Some(Self::Apk);
        }
        if cfg!(windows) {
            return Self::de_windows(&std::env::current_exe().ok()?);
        }
        if cfg!(target_os = "macos") {
            let exe = std::env::current_exe().ok()?;
            return Self::de_mac(&exe);
        }
        if !cfg!(target_os = "linux") {
            return None;
        }
        if let Some(fichier) = std::env::var_os("APPIMAGE") {
            return Some(Self::AppImage(fichier.into()));
        }
        let exe = std::env::current_exe().ok()?;
        if exe.starts_with(MAGASIN_DE_NIX) {
            return Self::de_nix(&super::version::Version::courante());
        }
        let possede = |outil: &str, option: &str| {
            std::process::Command::new(outil)
                .arg(option)
                .arg(&exe)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        };
        if possede("dpkg-query", "-S") {
            Some(Self::Deb(exe))
        } else if possede("rpm", "-qf") {
            Some(Self::Rpm(exe))
        } else {
            None
        }
    }

    /// **Pris dans Nix**, une version publiée demande s'il en existe une plus neuve. Le code du jour,
    /// compilé par Nix, est toujours plus neuf qu'elle : il ne demande rien.
    fn de_nix(version: &super::version::Version) -> Option<Self> {
        (!version.de_travail()).then_some(Self::Nix)
    }

    /// **Sur un Mac, l'application qui porte ce programme** ; lancée d'une copie du système, elle ne se remplace pas.
    fn de_mac(exe: &Path) -> Option<Self> {
        (!application_mac::est_une_copie_du_systeme(exe))
            .then(|| application_mac::de(exe).map(Self::Mac))
            .flatten()
    }

    /// **Glucose sait-il se remplacer lui-même ?** Sinon, il dit quoi faire.
    pub fn se_remplace(&self) -> bool {
        *self != Self::Nix
    }

    /// **Sous Windows, posé par son installeur** : le désinstalleur qu'il écrit à côté de
    /// `glucose.exe` (`outils/installeur/glucose.nsi`, `WriteUninstaller`) — l'équivalent de
    /// « l'exécutable appartient à un paquet » sous Linux. Une construction de travail
    /// (`cargo run`) n'en a pas : elle ne se propose aucune mise à jour, qui s'installerait
    /// ailleurs et fermerait la session d'essai.
    pub fn de_windows(exe: &Path) -> Option<Self> {
        exe.with_file_name(DESINSTALLEUR)
            .is_file()
            .then_some(Self::Nsis)
    }

    /// Son nom dans `latest.json`, après la plateforme : `windows-x86_64-nsis`,
    /// `linux-x86_64-deb`…
    pub fn nom(&self) -> &'static str {
        match self {
            Self::Nsis => "nsis",
            Self::AppImage(_) => "appimage",
            // Nix prend le `.deb` publié.
            Self::Deb(_) | Self::Nix => "deb",
            Self::Rpm(_) => "rpm",
            Self::Apk => "apk",
            Self::Mac(_) => "zip",
        }
    }

    /// L'extension d'un installeur de cette forme.
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Nsis => ".exe",
            Self::AppImage(_) => ".AppImage",
            Self::Deb(_) | Self::Nix => ".deb",
            Self::Rpm(_) => ".rpm",
            Self::Apk => ".apk",
            Self::Mac(_) => ".zip",
        }
    }

    /// **Les clés à lire dans `latest.json`, dans l'ordre de Tauri** : celle de cette forme
    /// d'abord, puis celle de la plateforme seule.
    pub fn cles(&self, plateforme: &str) -> [String; 2] {
        [
            format!("{plateforme}-{}", self.nom()),
            plateforme.to_string(),
        ]
    }

    /// **Pose ce qui a été vérifié**, pendant que Glucose tourne encore — sous Linux, un
    /// programme ouvert se remplace sans dommage : il garde l'ancien jusqu'à sa fin. Sous
    /// Windows, rien : l'installeur ne peut prendre la place que d'un Glucose fermé.
    /// Un paquet du système se revérifie du côté de l'administrateur, par sa `signature`
    /// (🐞 158) : il ne pose que ce qu'il a lui-même vérifié.
    pub fn poser(&self, installeur: &Path, signature: &str) -> Result<(), String> {
        match self {
            Self::Nsis => Ok(()),
            Self::AppImage(fichier) => poser_l_appimage(installeur, fichier),
            Self::Deb(programme) | Self::Rpm(programme) => {
                en_administrateur(programme, installeur, signature)
            }
            Self::Apk => crate::plateforme::installation::confier(installeur),
            Self::Mac(app) => application_mac::poser(installeur, app),
            Self::Nix => Err("Nix pose lui-même les versions de Glucose".to_string()),
        }
    }

    /// **Ce qui se lance quand Glucose se ferme** : l'installeur, qui relancera Glucose (les
    /// arguments de l'updater de Tauri) ; ou, sous Linux, Glucose lui-même, déjà remplacé.
    /// Sous Android, rien : le système a l'APK, et remplace Glucose quand il l'installe.
    pub fn relance(&self, installeur: &Path) -> Option<(PathBuf, &'static [&'static str])> {
        match self {
            Self::Nsis => Some((installeur.to_path_buf(), &["/P", "/R", "/UPDATE"])),
            Self::AppImage(programme) | Self::Deb(programme) | Self::Rpm(programme) => {
                Some((programme.clone(), &[]))
            }
            Self::Mac(app) => Some((application_mac::son_programme(app), &[])),
            Self::Apk | Self::Nix => None,
        }
    }
}

/// L'AppImage remplacé d'un bloc par ce qui a été vérifié.
fn poser_l_appimage(installeur: &Path, fichier: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        let octets = std::fs::read(installeur).map_err(|e| e.to_string())?;
        crate::persist::atomic::poser_un_programme_d_un_bloc(fichier, &octets)
            .map_err(|e| format!("{} : {e}", fichier.display()))
    }
    #[cfg(not(unix))]
    {
        let _ = (installeur, fichier);
        Err("un AppImage ne se pose que sous Linux".to_string())
    }
}

/// Un paquet du système, posé par ce Glucose relancé en administrateur ([`super::paquet`]).
fn en_administrateur(programme: &Path, paquet: &Path, signature: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        super::paquet::poser(programme, paquet, signature)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (programme, paquet, signature);
        Err("un paquet du système ne se pose que sous Linux".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Les noms et l'ordre de Tauri** : la clé de la forme d'abord, puis la plateforme.
    #[test]
    fn test_les_cles_suivent_l_ordre_de_tauri() {
        let deb = Installation::Deb("/usr/bin/glucose".into());
        assert_eq!(
            deb.cles("linux-x86_64"),
            ["linux-x86_64-deb".to_string(), "linux-x86_64".to_string()]
        );
        assert_eq!(
            Installation::Nsis.cles("windows-x86_64")[0],
            "windows-x86_64-nsis"
        );
        let appimage = Installation::AppImage("/home/x/Glucose.AppImage".into());
        assert_eq!(appimage.nom(), "appimage");
        assert_eq!(Installation::Rpm("/usr/bin/glucose".into()).nom(), "rpm");
    }

    /// **Sous Windows, seul un Glucose posé par son installeur se remplace** : à côté de
    /// `glucose.exe`, le désinstalleur que l'installeur écrit. Une construction de travail —
    /// `target\release\glucose-desktop.exe` — n'en a pas, et ne se propose rien.
    #[test]
    fn test_sous_windows_seul_un_glucose_installe_se_remplace() {
        let d = crate::epreuve::Dossier::nouveau("installation");
        let exe = d.join("glucose.exe");
        std::fs::write(&exe, b"x").unwrap();
        assert_eq!(
            Installation::de_windows(&exe),
            None,
            "une construction de travail"
        );
        std::fs::write(d.join(DESINSTALLEUR), b"x").unwrap();
        assert_eq!(Installation::de_windows(&exe), Some(Installation::Nsis));
    }

    /// **Le désinstalleur que Glucose cherche est celui que l'installeur écrit** : écrit deux
    /// fois, le nom divergerait un jour, et plus aucun Glucose installé ne se mettrait à jour.
    #[test]
    fn test_l_installeur_ecrit_le_desinstalleur_que_glucose_cherche() {
        let nsi = include_str!("../../../../outils/installeur/glucose.nsi");
        let attendue = format!("WriteUninstaller \"$INSTDIR\\{DESINSTALLEUR}\"");
        assert!(
            nsi.lines().any(|l| l.trim() == attendue),
            "glucose.nsi doit écrire {attendue}"
        );
    }

    /// **Ce qui se relance** : l'installeur et les arguments de Tauri sous Windows ; Glucose
    /// lui-même, déjà remplacé, sous Linux.
    #[test]
    fn test_ce_qui_se_relance() {
        let i = Path::new("Glucose_2.0.1_installeur.exe");
        assert_eq!(
            Installation::Nsis.relance(i),
            Some((i.to_path_buf(), &["/P", "/R", "/UPDATE"][..]))
        );
        let programme = PathBuf::from("/usr/bin/glucose");
        assert_eq!(
            Installation::Deb(programme.clone()).relance(i),
            Some((programme, &[][..]))
        );
        assert_eq!(
            Installation::Apk.relance(i),
            None,
            "Android remplace Glucose lui-même"
        );
    }

    /// **Sous Nix** : une version publiée veille, le code du jour non ; elle ne pose rien elle-même.
    #[test]
    fn nix_530_une_version_publiee_veille_sans_rien_poser() {
        let version = |v| super::super::version::Version::lire(v).unwrap();
        assert_eq!(Installation::de_nix(&version("2.0.4-dev")), None);
        let nix = Installation::de_nix(&version("2.0.4-beta.28")).expect("elle veille");
        assert!(!nix.se_remplace() && nix.poser(Path::new("g.deb"), "").is_err());
        assert_eq!(nix.relance(Path::new("g.deb")), None);
        assert!(Installation::Apk.se_remplace());
    }

    /// **Sur un Mac** : l'application rangée se remplace et se relance ; la copie du système dit de la glisser.
    #[test]
    fn mac_51_rangee_elle_se_remplace_sinon_elle_le_dit() {
        let exe = Path::new("/Applications/Glucose.app/Contents/MacOS/glucose");
        let mac = Installation::de_mac(exe).expect("rangée");
        assert!(mac.se_remplace());
        assert_eq!(mac.cles("darwin-aarch64")[0], "darwin-aarch64-zip");
        let relancee = mac.relance(Path::new("g.zip")).map(|r| r.0);
        assert_eq!(relancee.as_deref(), Some(exe));
        let copie =
            "/private/var/folders/x/T/AppTranslocation/1/d/Glucose.app/Contents/MacOS/glucose";
        assert_eq!(Installation::de_mac(Path::new(copie)), None);
        assert_eq!(Ailleurs::de(Path::new(copie)).quoi_faire(), GLISSE_MOI);
        assert_eq!(Installation::de_mac(Path::new("/x/glucose-desktop")), None);
        let ailleurs = "/Applications/Glucose.app/Contents/Resources/glucose";
        assert_eq!(Installation::de_mac(Path::new(ailleurs)), None);
    }

    /// **Sous Android, l'APK et ses clés** (MAJ-ANDROID-1) : `android-aarch64-apk`, puis la
    /// plateforme seule, comme le manifeste les écrit ; et sans installeur du système, poser
    /// le dit au lieu de faire semblant.
    #[test]
    fn test_maj_android_1_l_apk_et_ses_cles() {
        assert_eq!(
            Installation::Apk.cles("android-aarch64"),
            [
                "android-aarch64-apk".to_string(),
                "android-aarch64".to_string()
            ]
        );
        assert_eq!(Installation::Apk.extension(), ".apk");
        let manifeste = include_str!("../../../../outils/publication/manifeste.py");
        for cle in [
            "android-aarch64",
            "android-aarch64-apk",
            "android-armv7",
            "android-armv7-apk",
        ] {
            assert!(
                manifeste.contains(&format!("\"{cle}\": apk")),
                "le manifeste écrit {cle}"
            );
        }
    }
}
