use super::*;
use crate::dock::{Cote, TabId};

fn dossier(nom: &str) -> std::path::PathBuf {
    let ici = std::env::temp_dir().join(format!("glucose-preset-{nom}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ici);
    std::fs::create_dir_all(&ici).expect("le dossier d'essai");
    ici
}

/// Les accords qui lancent cette commande, dits.
fn accords(app: &GlucoseApp, id: &str) -> Vec<String> {
    app.ui
        .clavier
        .accords_de(id)
        .iter()
        .map(glucose_core::raccourcis::Accord::dire)
        .collect()
}

/// Un preset à lui, « Mien » : ses tiroirs et ses couleurs.
fn le_mien(ici: &std::path::Path) {
    let mien = ici.join(presets::DOSSIER).join("Mien");
    std::fs::create_dir_all(&mien).expect("son dossier");
    std::fs::write(mien.join("disposition.txt"), "time-machine droite\n").expect("ses tiroirs");
    std::fs::write(mien.join("theme.txt"), "bg_canvas #102030\n").expect("ses couleurs");
}

/// **Le preset nommé se pose au lancement** : les accords de PureRef, sous les siens.
#[test]
fn preset_2_le_preset_nomme_se_pose_au_lancement() {
    let ici = dossier("lancement");
    std::fs::write(ici.join(presets::FICHIER), "PureRef\n").expect("preset.txt");
    std::fs::write(ici.join("raccourcis.txt"), "Ctrl+K tout-cadrer\n").expect("les siens");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    assert_eq!(app.disque.preset_choisi.nom, "PureRef");
    assert!(accords(&app, "ouvrir").contains(&"Ctrl+L".to_string()));
    assert!(
        accords(&app, "tout-cadrer").contains(&"Ctrl+K".to_string()),
        "les siens restent au-dessus"
    );
    assert!(!accords(&app, "nouveau-document").contains(&"Ctrl+K".to_string()));
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Un nom qu'aucun preset ne porte se dit**, et Glucose reprend le sien.
#[test]
fn preset_2_un_preset_disparu_se_dit() {
    let ici = dossier("disparu");
    std::fs::write(ici.join(presets::FICHIER), "Fantome\n").expect("preset.txt");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    assert_eq!(app.disque.preset_choisi, Preset::de_glucose());
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        dit.contains("« Fantome »") && dit.contains("n'existe plus"),
        "{dit}"
    );
    let _ = std::fs::remove_dir_all(&ici);
}

/// **« Preset… » puis un bouton** : retenu dans `preset.txt`, ses accords aussitôt ; ses couleurs
/// au prochain lancement, et le message le dit.
#[test]
fn preset_2_choisir_un_preset() {
    let ici = dossier("choisir");
    le_mien(&ici);
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    app.executer(crate::commandes::Commande::ChoisirUnPreset);
    let Some((question, Suite::Preset(noms))) = app.ui.question.clone() else {
        panic!("la question du preset");
    };
    assert_eq!(noms, [presets::GLUCOSE, "PureRef", "Mien"]);
    assert_eq!(question.focus, 0, "Glucose, le choisi");
    let fond = app.renderer.theme.bg_canvas;
    app.choisir_le_preset(&noms, Reponse::Choix(2));
    assert_eq!(
        app.dock_manager.cote(TabId::Temps),
        Cote::Droite,
        "aussitôt"
    );
    assert_eq!(app.renderer.theme.bg_canvas, fond, "pas à moitié");
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        dit.contains("« Mien »") && dit.contains("prochain lancement"),
        "{dit}"
    );
    app.ui.question = None;
    app.demander_le_preset();
    assert_eq!(app.ui.question.as_ref().map(|q| q.0.focus), Some(2), "Mien en évidence");
    app.ui.question = None;
    let retenu = std::fs::read_to_string(ici.join(presets::FICHIER)).expect("retenu");
    assert_eq!(retenu.trim(), "Mien");
    let mut suivant = GlucoseApp::new();
    suivant.habiter(&ici);
    assert_ne!(
        suivant.renderer.theme.bg_canvas, fond,
        "ses couleurs, relancé"
    );
    app.choisir_le_preset(&noms, Reponse::Choix(1));
    assert!(accords(&app, "ouvrir").contains(&"Ctrl+L".to_string()));
    assert_eq!(app.dock_manager.cote(TabId::Temps), Cote::Gauche);
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Ses tiroirs se posent sur ceux du preset** : « Remettre » rend ceux du preset, et son
/// fichier ne dit que ce qui diffère d'eux.
#[test]
fn preset_2_remettre_rend_les_tiroirs_du_preset() {
    let ici = dossier("remettre");
    le_mien(&ici);
    std::fs::write(ici.join(presets::FICHIER), "Mien\n").expect("preset.txt");
    std::fs::write(ici.join("disposition.txt"), "time-machine gauche\n").expect("les siens");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    assert_eq!(
        app.dock_manager.cote(TabId::Temps),
        Cote::Gauche,
        "le sien dessus"
    );
    app.executer(crate::commandes::Commande::RemettreLesTiroirs);
    assert_eq!(
        app.dock_manager.cote(TabId::Temps),
        Cote::Droite,
        "celui du preset"
    );
    let ecrit = std::fs::read_to_string(ici.join("disposition.txt")).expect("écrit");
    assert!(
        ecrit.lines().all(|l| l.is_empty() || l.starts_with('#')),
        "{ecrit}"
    );
    let _ = std::fs::remove_dir_all(&ici);
}

/// **Une faute dans un de ses presets se dit**, avec sa couche et sa ligne.
#[test]
fn preset_2_une_faute_du_preset_se_dit() {
    let ici = dossier("faute");
    let mien = ici.join(presets::DOSSIER).join("Mien");
    std::fs::create_dir_all(&mien).expect("son dossier");
    std::fs::write(mien.join("disposition.txt"), "chronos droite\n").expect("faux");
    std::fs::write(ici.join(presets::FICHIER), "Mien\n").expect("preset.txt");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        dit.contains("Le preset « Mien » : disposition.txt, ligne 1") && dit.contains("chronos"),
        "{dit}"
    );
    let _ = std::fs::remove_dir_all(&ici);
}
