use super::*;
use tiny_skia::Color;

/// Un dossier d'application à soi, vide, pour une épreuve.
fn dossier(nom: &str) -> std::path::PathBuf {
    let ici = std::env::temp_dir().join(format!("glucose-theme-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ici);
    std::fs::create_dir_all(&ici).expect("le dossier d'essai");
    ici
}

/// **Son thème se pose sur celui de Glucose** au lancement : ce qu'il dit change, le reste reste.
#[test]
fn theme_1_son_theme_se_pose_sur_celui_de_glucose() {
    let ici = dossier("pose");
    std::fs::write(ici.join(FICHIER), "# le mien\nbg_canvas #102030\n").expect("theme.txt");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    let theme = &app.renderer.theme;
    assert_eq!(theme.bg_canvas, Color::from_rgba8(0x10, 0x20, 0x30, 255));
    assert_eq!(theme.bg_header, Theme::dark().bg_header);
    assert!(
        !app.ui.toast_message().unwrap_or_default().contains("thème"),
        "rien à dire"
    );
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Sans fichier, le thème de Glucose** ; et une application d'épreuve ne lit jamais celui de
/// l'utilisateur.
#[test]
fn theme_1_sans_fichier_le_theme_de_glucose() {
    let ici = dossier("absent");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    assert_eq!(
        format!("{:?}", app.renderer.theme),
        format!("{:?}", Theme::dark())
    );
    assert!(!app.ui.toast_message().unwrap_or_default().contains("thème"));
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Une faute se dit, avec celle des raccourcis** : un seul message à la fois, aucun n'efface
/// l'autre ; la ligne juste s'applique quand même.
#[test]
fn theme_1_une_faute_se_dit_avec_celle_des_raccourcis() {
    let ici = dossier("fautes");
    std::fs::write(ici.join(FICHIER), "link #ff0000\nbg_canvaz #000000\n").expect("theme.txt");
    std::fs::write(
        ici.join(crate::commandes::utilisateur::FICHIER),
        "Ctrl+Truc annuler\n",
    )
    .expect("raccourcis.txt");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("Tes raccourcis"), "{dit}");
    assert!(
        dit.contains("Ton thème (theme.txt) : ligne 2") && dit.contains("bg_canvaz"),
        "{dit}"
    );
    assert_eq!(app.renderer.theme.link, Color::from_rgba8(255, 0, 0, 255));
    let _ = std::fs::remove_dir_all(&ici);
}
