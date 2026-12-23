//! **De quel code vient ce Glucose** (🐞 257, fiche 523) : une version publiée se nomme par son numéro ; entre deux,
//! par la dernière publiée, le jour et l'empreinte du code. Lancé par `nix run`, il s'appelait « 2.0.4-dev » d'un jour
//! à l'autre : rien ne disait s'il était neuf.
//!
//! L'origine est une phrase déjà faite, écrite par ce qui construit. Le paquet Nix la pose **à côté** du programme
//! (`share/glucose/origine`) : dans le programme, elle le ferait recompiler en entier à chaque commit, même d'une
//! ligne du README. Une construction ordinaire peut la porter en elle (`GLUCOSE_ORIGINE`).

use super::version::Version;
use std::path::Path;

/// Une phrase d'une ligne ; au-delà, ce n'est pas la nôtre.
const LONGUEUR_LUE: usize = 200;

/// **Sa version en mots**, celle des réglages.
pub fn dite() -> String {
    dite_de(&Version::courante(), origine().as_deref())
}

/// **Sa version pour un terminal** (`--version`) : le numéro d'abord, que lisent les scripts.
pub fn pour_un_terminal() -> String {
    let version = Version::courante();
    match origine().filter(|_| version.de_travail()) {
        Some(o) => format!("Glucose {version} ({o})"),
        None => format!("Glucose {version}"),
    }
}

/// Une version publiée n'a pas besoin d'origine : son numéro dit tout.
fn dite_de(version: &Version, origine: Option<&str>) -> String {
    match origine {
        _ if !version.de_travail() => format!("Glucose {version}"),
        Some(o) => format!("Glucose entre deux versions : {o}"),
        None => format!("Glucose {version} : une version de travail, construite sur cette machine"),
    }
}

/// Celle posée à côté du programme, sinon celle qu'il porte.
fn origine() -> Option<String> {
    let posee = std::env::current_exe().ok().and_then(|e| a_cote_de(&e));
    posee.or_else(|| option_env!("GLUCOSE_ORIGINE").and_then(une_ligne))
}

/// `…/bin/glucose-desktop` → `…/share/glucose/origine`.
fn a_cote_de(exe: &Path) -> Option<String> {
    let racine = exe.parent().filter(|d| d.ends_with("bin"))?.parent()?;
    une_ligne(&std::fs::read_to_string(racine.join("share/glucose/origine")).ok()?)
}

fn une_ligne(texte: &str) -> Option<String> {
    let ligne: String = texte
        .lines()
        .next()?
        .trim()
        .chars()
        .take(LONGUEUR_LUE)
        .collect();
    (!ligne.is_empty()).then_some(ligne)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(texte: &str) -> Version {
        Version::lire(texte).expect("une version")
    }

    #[test]
    fn origine_257_une_version_publiee_dit_son_numero_seul() {
        assert_eq!(
            dite_de(&v("2.0.4-beta.26"), Some("le code du 23/12/2026")),
            "Glucose 2.0.4-beta.26"
        );
        assert_eq!(dite_de(&v("2.0.4"), None), "Glucose 2.0.4");
    }

    #[test]
    fn origine_257_entre_deux_versions_le_jour_et_l_empreinte() {
        let o = "le code du 23/12/2026 (1b6c02e), plus neuf que la 2.0.4-beta.25";
        let dit = dite_de(&v("2.0.4-dev"), Some(o));
        assert!(dit.contains(o), "{dit}");
        assert!(
            !dit.contains("dev"),
            "le mot qui ne lui disait rien : {dit}"
        );
        let sans = dite_de(&v("2.0.4-dev"), None);
        assert!(
            sans.contains("2.0.4-dev") && sans.contains("version de travail"),
            "{sans}"
        );
    }

    /// Comme le paquet Nix la pose ; ailleurs que sous un `bin`, un dossier `share` voisin n'est pas le sien.
    #[test]
    fn origine_257_se_lit_a_cote_du_programme() {
        let d = std::env::temp_dir().join(format!("glucose-origine-{}", std::process::id()));
        std::fs::create_dir_all(d.join("share/glucose")).expect("le dossier");
        let fichier = d.join("share/glucose/origine");
        std::fs::write(&fichier, "le code du 23/12/2026\nautre chose\n").expect("l'origine");
        let lue = |sous: &str| a_cote_de(&d.join(sous).join("glucose-desktop"));
        assert_eq!(lue("bin").as_deref(), Some("le code du 23/12/2026"));
        assert_eq!(lue("release"), None);
        std::fs::write(&fichier, "\n").expect("une origine vide");
        assert_eq!(lue("bin"), None);
        std::fs::write(&fichier, "é".repeat(5000)).expect("une origine trop longue");
        assert_eq!(lue("bin").map(|l| l.chars().count()), Some(LONGUEUR_LUE));
        let _ = std::fs::remove_dir_all(d);
    }
}
