//! **De faux `zenity` et `kdialog`** : un script du dépôt (`faux.sh`) qui note ses arguments et
//! rend ce qu'on lui dit. Le vrai `zenity` se prouve au pilote (fiche 396).

use super::{choisir_dans, Mode};
use crate::dialogue::{fichier, Fichier};
use crate::epreuve::Dossier;
use std::path::{Path, PathBuf};

/// Un faux programme `nom` dans `dossier` : un lien vers `faux.sh`, qui note ses arguments
/// dans `<nom>.args`, écrit `sortie` et rend `code`.
fn faux(dossier: &Path, nom: &str, sortie: &str, code: i32) {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/dialogue/zenity_kdialog/faux.sh");
    std::os::unix::fs::symlink(script, dossier.join(nom)).expect("le lien");
    std::fs::write(dossier.join(format!("{nom}.sortie")), sortie).expect("sa sortie");
    std::fs::write(dossier.join(format!("{nom}.code")), code.to_string()).expect("son code");
}

/// Les arguments qu'a reçus le faux `nom`.
fn arguments(dossier: &Path, nom: &str) -> Vec<String> {
    std::fs::read_to_string(dossier.join(format!("{nom}.args")))
        .expect("le programme a tourné")
        .split('\0')
        .filter(|a| !a.is_empty())
        .map(str::to_string)
        .collect()
}

fn images() -> Fichier {
    fichier().filtre("Images", &["jpg", "png"])
}

fn lancer(d: &Path, f: &Fichier, mode: Mode) -> Result<Option<Vec<PathBuf>>, String> {
    choisir_dans(d.as_os_str(), Path::new("/maison"), f, mode)
}

#[test]
fn test_396_zenity_annule_rend_rien() {
    let d = Dossier::nouveau("zenity-annule");
    faux(&d, "zenity", "", 1);
    faux(&d, "kdialog", "/ne/doit/pas", 0);
    assert_eq!(lancer(&d, &images(), Mode::Un), Ok(None));
    assert!(!d.join("kdialog.args").exists(), "renoncer ne rouvre rien");
}

#[test]
fn test_396_ni_zenity_ni_kdialog_le_dit() {
    let d = Dossier::nouveau("zenity-absent");
    let e = lancer(&d, &images(), Mode::Un).expect_err("aucun sélecteur");
    assert!(
        e.contains("zenity absent") && e.contains("kdialog absent"),
        "{e}"
    );
}

#[test]
fn test_396_plusieurs_fichiers_un_par_ligne() {
    let d = Dossier::nouveau("zenity-plusieurs");
    faux(&d, "zenity", "/a/été photo.JPG\n/b/c|d.png\n", 0);
    let choisis = lancer(&d, &images(), Mode::Plusieurs).expect("pas d'erreur");
    assert_eq!(
        choisis,
        Some(vec![
            PathBuf::from("/a/été photo.JPG"),
            PathBuf::from("/b/c|d.png")
        ])
    );
    let a = arguments(&d, "zenity");
    assert!(a.contains(&"--multiple".into()), "{a:?}");
    assert!(a.contains(&"--separator=\n".into()), "{a:?}");
}

#[test]
fn test_396_un_dossier_sans_filtre() {
    let d = Dossier::nouveau("zenity-dossier");
    faux(&d, "zenity", "/maison/photos\n", 0);
    let choisis = lancer(&d, &images(), Mode::Dossier).expect("pas d'erreur");
    assert_eq!(choisis, Some(vec![PathBuf::from("/maison/photos")]));
    let a = arguments(&d, "zenity");
    assert!(a.contains(&"--directory".into()), "{a:?}");
    assert!(a.contains(&"--filename=/maison/".into()), "{a:?}");
    assert!(!a.iter().any(|x| x.starts_with("--file-filter")), "{a:?}");
}

#[test]
fn test_396_enregistrer_propose_le_nom_et_confirme() {
    let d = Dossier::nouveau("zenity-enregistrer");
    faux(&d, "zenity", "/maison/essai\n", 0);
    let f = fichier()
        .filtre("Glucose", &["glucose"])
        .nom("Sans titre.glucose".into());
    let choisis = lancer(&d, &f, Mode::Enregistrer).expect("pas d'erreur");
    assert_eq!(choisis, Some(vec![PathBuf::from("/maison/essai")]));
    let a = arguments(&d, "zenity");
    for attendu in [
        "--save",
        "--confirm-overwrite",
        "--filename=/maison/Sans titre.glucose",
    ] {
        assert!(a.contains(&attendu.into()), "{attendu} : {a:?}");
    }
}

#[test]
fn test_396_les_filtres_sans_casse() {
    let d = Dossier::nouveau("zenity-filtres");
    faux(&d, "zenity", "/a.jpg\n", 0);
    let _ = lancer(&d, &images(), Mode::Un);
    let a = arguments(&d, "zenity");
    assert!(
        a.contains(&"--file-filter=Images | *.[jJ][pP][gG] *.[pP][nN][gG]".into()),
        "{a:?}"
    );
}

/// **`kdialog` prend la suite** d'un `zenity` absent, ou qui échoue autrement qu'en renonçant.
#[test]
fn test_396_kdialog_apres_zenity() {
    let d = Dossier::nouveau("kdialog-seul");
    faux(&d, "kdialog", "/a/b.png\n/c.jpg\n", 0);
    let choisis = lancer(&d, &images(), Mode::Plusieurs).expect("pas d'erreur");
    assert_eq!(
        choisis,
        Some(vec![PathBuf::from("/a/b.png"), PathBuf::from("/c.jpg")])
    );
    let a = arguments(&d, "kdialog");
    assert_eq!(
        a,
        [
            "--getopenfilename",
            "/maison",
            "*.[jJ][pP][gG] *.[pP][nN][gG]|Images",
            "--multiple",
            "--separate-output"
        ]
    );
    let d = Dossier::nouveau("zenity-casse");
    faux(&d, "zenity", "", 255);
    faux(&d, "kdialog", "/maison/x.glucose\n", 0);
    let f = fichier()
        .filtre("Glucose", &["glucose"])
        .nom("x.glucose".into());
    let choisis = lancer(&d, &f, Mode::Enregistrer).expect("kdialog a répondu");
    assert_eq!(choisis, Some(vec![PathBuf::from("/maison/x.glucose")]));
    assert_eq!(
        arguments(&d, "kdialog")[..2],
        ["--getsavefilename", "/maison/x.glucose"]
    );
}
