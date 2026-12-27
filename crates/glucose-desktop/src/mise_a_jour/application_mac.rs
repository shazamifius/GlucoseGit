//! **L'application du Mac, remplacée d'un bloc.** Glucose y est un dossier, `Glucose.app` : la suivante s'ouvre à côté, dans
//! le même dossier, sa signature se vérifie, puis les deux échangent leur place d'un seul geste. Jusque-là, l'ancienne n'a
//! pas bougé ; un échec la laisse où elle est.
//!
//! **Ouverte depuis Téléchargements sans avoir été déplacée**, macOS la lance d'une copie en lecture seule, rangée ailleurs
//! (« App Translocation ») : la remplacer là ne servirait à rien. Glucose le voit à son chemin, et le dit.

use std::path::{Path, PathBuf};

/// L'application qui porte ce programme : `…/Glucose.app/Contents/MacOS/glucose`. Rien pour un programme nu, compilé ici.
pub fn de(exe: &Path) -> Option<PathBuf> {
    let app = exe
        .parent()
        .filter(|d| d.ends_with("Contents/MacOS"))?
        .ancestors()
        .nth(2)?;
    app.extension()
        .is_some_and(|e| e == "app")
        .then(|| app.to_path_buf())
}

/// macOS la fait-il tourner d'une copie rangée ailleurs ?
pub fn est_une_copie_du_systeme(exe: &Path) -> bool {
    exe.components()
        .any(|c| c.as_os_str() == "AppTranslocation")
}

/// Le programme à lancer dans cette application.
pub fn son_programme(app: &Path) -> PathBuf {
    app.join("Contents/MacOS/glucose")
}

/// **Pose l'application de cette archive à la place de celle-ci.** L'archive a déjà été vérifiée par notre clé.
#[cfg(target_os = "macos")]
pub fn poser(archive: &Path, app: &Path) -> Result<(), String> {
    let parent = app.parent().ok_or("l'application n'a pas de dossier")?;
    let a_cote = parent.join(format!(".Glucose-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&a_cote);
    std::fs::create_dir(&a_cote).map_err(|e| format!("{} : {e}", parent.display()))?;
    let fait = ouvrir(archive, &a_cote).and_then(|neuve| {
        crate::persist::atomic::echanger(&neuve, app)
            .map_err(|e| format!("{} : {e}", app.display()))
    });
    // L'ancienne, si l'échange s'est fait ; la neuve, sinon.
    let _ = std::fs::remove_dir_all(&a_cote);
    fait
}

/// L'application que porte l'archive, ouverte là, sa signature entière.
#[cfg(target_os = "macos")]
fn ouvrir(archive: &Path, dossier: &Path) -> Result<PathBuf, String> {
    let lancer = |outil: &str, arguments: &[&std::ffi::OsStr]| {
        let sortie = (std::process::Command::new(outil).args(arguments).output())
            .map_err(|e| format!("{outil} : {e}"))?;
        sortie.status.success().then_some(()).ok_or_else(|| {
            format!(
                "{outil} : {}",
                String::from_utf8_lossy(&sortie.stderr).trim()
            )
        })
    };
    let (extraire, entiere) = (["-x", "-k"], ["--verify", "--strict"]);
    let [x, k] = extraire.map(std::ffi::OsStr::new);
    lancer(
        "/usr/bin/ditto",
        &[x, k, archive.as_ref(), dossier.as_ref()],
    )?;
    let neuve = dossier.join("Glucose.app");
    let [verifier, strict] = entiere.map(std::ffi::OsStr::new);
    lancer("/usr/bin/codesign", &[verifier, strict, neuve.as_ref()])?;
    Ok(neuve)
}

/// Ailleurs que sur un Mac, il n'y a pas d'application à remplacer.
#[cfg(not(target_os = "macos"))]
pub fn poser(_archive: &Path, _app: &Path) -> Result<(), String> {
    Err("une application de Mac ne se pose que sur un Mac".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_51_l_application_se_reconnait_a_son_chemin() {
        let app = Path::new("/Applications/Glucose.app");
        assert_eq!(de(&son_programme(app)).as_deref(), Some(app));
        for ailleurs in [
            "/Users/x/target/release/glucose-desktop",
            "/Applications/Glucose.app/glucose",
            "/x/Contents/MacOS/glucose",
        ] {
            assert_eq!(de(Path::new(ailleurs)), None, "{ailleurs}");
        }
        let copie =
            "/private/var/folders/x/T/AppTranslocation/1-2/d/Glucose.app/Contents/MacOS/glucose";
        assert!(est_une_copie_du_systeme(Path::new(copie)));
        assert!(!est_une_copie_du_systeme(&son_programme(app)));
    }

    /// Une application qui ne contient que ces mots, signée, et son archive.
    #[cfg(target_os = "macos")]
    fn batir(dossier: &Path, mots: &str) -> (PathBuf, PathBuf) {
        let app = dossier.join("Glucose.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::copy("/usr/bin/true", son_programme(&app)).unwrap();
        std::fs::create_dir_all(app.join("Contents/Resources")).unwrap();
        std::fs::write(app.join("Contents/Resources/mots"), mots).unwrap();
        let plist = include_str!("../../../../outils/mac/Info.plist");
        std::fs::write(app.join("Contents/Info.plist"), plist).unwrap();
        let archive = dossier.join("g.zip");
        for (outil, arguments) in [
            ("codesign", vec!["--force", "--sign", "-", "Glucose.app"]),
            (
                "ditto",
                vec!["-c", "-k", "--keepParent", "Glucose.app", "g.zip"],
            ),
        ] {
            let mut c = std::process::Command::new(outil);
            assert!(c
                .args(arguments)
                .current_dir(dossier)
                .status()
                .unwrap()
                .success());
        }
        (app, archive)
    }

    /// La suivante prend la place, et rien ne reste à côté ; abîmée, elle ne la prend pas, et l'ancienne reste entière.
    #[cfg(target_os = "macos")]
    #[test]
    fn mac_51_la_suivante_prend_la_place_ou_rien_ne_bouge() {
        let d = crate::epreuve::Dossier::nouveau("mac-51");
        for nom in ["ici", "neuve", "abimee"] {
            std::fs::create_dir(d.join(nom)).unwrap();
        }
        let (app, _) = batir(&d.join("ici"), "ancienne");
        std::fs::remove_file(d.join("ici/g.zip")).unwrap();
        let lire = || std::fs::read_to_string(app.join("Contents/Resources/mots")).unwrap();
        let (abimee, archive) = batir(&d.join("abimee"), "neuve");
        std::fs::write(abimee.join("Contents/Resources/mots"), "touchée").unwrap();
        std::fs::remove_file(&archive).unwrap();
        let refaire = ["-c", "-k", "--keepParent"];
        let mut c = std::process::Command::new("ditto");
        assert!(c
            .args(refaire)
            .arg(&abimee)
            .arg(&archive)
            .status()
            .unwrap()
            .success());
        assert!(poser(&archive, &app).is_err());
        assert_eq!(lire(), "ancienne");
        let (_, archive) = batir(&d.join("neuve"), "neuve");
        poser(&archive, &app).expect("posée");
        assert_eq!(lire(), "neuve");
        assert_eq!(std::fs::read_dir(d.join("ici")).unwrap().count(), 1);
    }
}
