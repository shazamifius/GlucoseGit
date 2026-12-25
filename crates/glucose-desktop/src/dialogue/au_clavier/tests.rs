//! Les épreuves du chemin écrit à la main (decisions/23, étape 3) : ce que chaque sélecteur
//! accepte, et la question — par sa vraie réponse, comme l'utilisateur la donne.

use super::*;
use crate::ui::question::Suite;

/// Un dossier à cette épreuve, avec un fichier « a.png » et un sous-dossier « sous ».
fn dossier(nom: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("glucose-clavier-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("sous")).expect("le dossier");
    std::fs::write(d.join("a.png"), b"x").expect("le fichier");
    d
}

/// **Chaque sélecteur n'accepte que ce qu'il sait servir** : un fichier pour ouvrir, un dossier
/// pour un dossier, un dossier existant où enregistrer ; `~` est la maison ; un chemin relatif
/// ou vide ne désigne rien.
#[test]
fn test_chemin_ecrit_1_chaque_selecteur_n_accepte_que_ce_qu_il_sert() {
    let d = dossier("accepte");
    let a = d.join("a.png");
    let s = |p: &Path| p.display().to_string();
    let ok = |t: &str, m| chemin_ecrit(t, m, Some(&d));
    assert_eq!(ok(&s(&a), Mode::Un), Ok(a.clone()));
    assert_eq!(
        ok(&format!("  {}  ", s(&a)), Mode::Plusieurs),
        Ok(a.clone())
    );
    assert!(
        ok(&s(&d.join("sous")), Mode::Un).is_err(),
        "un dossier n'est pas un fichier"
    );
    assert!(
        ok(&s(&d.join("b.png")), Mode::Un).is_err(),
        "un fichier absent"
    );
    assert_eq!(ok(&s(&d.join("sous")), Mode::Dossier), Ok(d.join("sous")));
    assert!(
        ok(&s(&a), Mode::Dossier).is_err(),
        "un fichier n'est pas un dossier"
    );
    assert_eq!(
        ok(&s(&d.join("b.glucose")), Mode::Enregistrer),
        Ok(d.join("b.glucose"))
    );
    assert!(
        ok(&s(&d.join("rien/b.glucose")), Mode::Enregistrer).is_err(),
        "son dossier manque"
    );
    assert!(
        ok(&s(&d.join("sous")), Mode::Enregistrer).is_err(),
        "on n'écrit pas un dossier"
    );
    assert_eq!(ok("~/a.png", Mode::Un), Ok(a.clone()));
    assert_eq!(ok("~", Mode::Dossier), Ok(d.clone()));
    // Relatif : même un fichier qui existe depuis le dossier courant (celui de la caisse).
    assert!(ok("Cargo.toml", Mode::Un).is_err(), "relatif");
    assert!(ok("   ", Mode::Enregistrer).is_err(), "vide");
    let _ = std::fs::remove_dir_all(&d);
}

/// Ce que dit la question posée, et sa suite.
fn posee(app: &GlucoseApp) -> (String, String, Suite) {
    let Some((q, suite)) = &app.ui.question else {
        panic!("aucune question posée");
    };
    let champ = q.champ.as_ref().expect("un champ").texte.clone();
    (q.texte.clone(), champ, suite.clone())
}

/// Écrit `texte` dans le champ, puis répond.
fn repondre(app: &mut GlucoseApp, texte: &str, reponse: Reponse) {
    if let Some((q, _)) = &mut app.ui.question {
        q.champ.as_mut().expect("un champ").texte = texte.to_string();
    }
    app.repondre_a_la_question(Some(reponse));
}

/// **Le chemin écrit part comme un choix du sélecteur** : une image enregistrée là où on l'a
/// écrit ; un chemin qui ne convient pas repose la question, ce qu'on avait écrit gardé et ce qui
/// ne va pas dit ; un fichier qui existe ne s'écrase qu'à la seconde validation.
#[test]
fn test_chemin_ecrit_2_le_chemin_ecrit_part_comme_un_choix() {
    let d = dossier("part");
    let mut app = GlucoseApp::new();
    let demande = Demande::EnregistrerLImage(b"octets".to_vec(), "png");
    app.demander_un_chemin((demande, Mode::Enregistrer), "/".into(), (None, None));
    // Son dossier n'existe pas : la question revient, le texte gardé.
    let faux = d.join("rien/b.png").display().to_string();
    repondre(&mut app, &faux, Reponse::Oui);
    let (texte, champ, _) = posee(&app);
    assert!(texte.contains("n'existe pas"), "{texte}");
    assert_eq!(champ, faux);
    // Un fichier qui existe : « Remplacer » d'abord, rien d'écrit.
    let a = d.join("a.png");
    repondre(&mut app, &a.display().to_string(), Reponse::Oui);
    let (texte, _, suite) = posee(&app);
    assert!(texte.contains("existe déjà"), "{texte}");
    assert!(matches!(
        suite,
        Suite::Chemin(Attente {
            remplacer: Some(_),
            ..
        })
    ));
    assert_eq!(std::fs::read(&a).ok(), Some(b"x".to_vec()));
    // La seconde validation l'écrase.
    repondre(&mut app, &a.display().to_string(), Reponse::Oui);
    assert!(app.ui.question.is_none(), "la question est close");
    assert_eq!(std::fs::read(&a).ok(), Some(b"octets".to_vec()));
    let _ = std::fs::remove_dir_all(&d);
}

/// **Renoncer, c'est renoncer au sélecteur** : rien n'est écrit, et ce qui attendait
/// l'enregistrement le sait — comme quand on ferme le sélecteur du portail.
#[test]
fn test_chemin_ecrit_3_renoncer_ne_fait_rien() {
    let d = dossier("renoncer");
    let mut app = GlucoseApp::new();
    let demande = Demande::EnregistrerLImage(b"octets".to_vec(), "png");
    app.demander_un_chemin((demande, Mode::Enregistrer), "/".into(), (None, None));
    let b = d.join("b.png");
    repondre(&mut app, &b.display().to_string(), Reponse::Annuler);
    assert!(app.ui.question.is_none());
    assert!(!b.exists(), "rien n'est écrit");
    let _ = std::fs::remove_dir_all(&d);
}

/// **Le champ propose la maison, et le nom proposé** par celui qui demande.
#[test]
fn test_chemin_ecrit_4_le_champ_propose_la_maison_et_le_nom() {
    let propose = propose(Some("Sans titre.glucose"));
    assert!(propose.ends_with("/Sans titre.glucose"), "{propose}");
    assert!(propose.starts_with('/'), "{propose}");
}

/// **Ouvrir un fichier qui existe ne demande rien** : « Remplacer » n'est que pour écrire.
#[test]
fn test_chemin_ecrit_5_ouvrir_ne_demande_pas_de_remplacer() {
    let d = dossier("ouvrir");
    let mut app = GlucoseApp::new();
    app.demander_un_chemin(
        (
            Demande::ImporterDesImages(app.endroit((0.0, 0.0))),
            Mode::Un,
        ),
        "/".into(),
        (None, None),
    );
    repondre(
        &mut app,
        &d.join("a.png").display().to_string(),
        Reponse::Oui,
    );
    let reste = app.ui.question.as_ref().map(|(q, _)| q.texte.clone());
    assert!(
        !reste.is_some_and(|t| t.contains("existe déjà")),
        "aucun « Remplacer » pour ouvrir"
    );
    let _ = std::fs::remove_dir_all(&d);
}
