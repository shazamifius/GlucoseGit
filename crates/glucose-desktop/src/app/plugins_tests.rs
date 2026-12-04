use super::*;
use crate::plugins::{Paquet, Source};
use crate::presets::Preset;

fn paquet(theme: &str, empreinte: &str) -> Paquet {
    Paquet {
        preset: Preset {
            nom: "nuit".into(),
            theme: theme.into(),
            ..Preset::default()
        },
        source: Source {
            compte: "moi".into(),
            depot: "themes".into(),
            reference: None,
            dossier: "nuit".into(),
        },
        empreinte: empreinte.into(),
    }
}

fn question_de(app: &GlucoseApp) -> (String, Etape) {
    match app.ui.question.clone() {
        Some((q, Suite::Plugin(e))) => (q.titre, e),
        autre => panic!("la question d'un plugin, pas {autre:?}"),
    }
}

/// **La liste des plugins installés, jusqu'au bout** : le bouton de chacun, puis « Retirer » —
/// le dossier s'en va, et l'interface revient à celle de Glucose s'il était choisi ; « Mettre à
/// jour » remplace, et un plugin déjà à jour le dit sans rien poser.
#[test]
fn plugins_9_la_liste_met_a_jour_et_retire_un_plugin_installe() {
    let ici = std::env::temp_dir().join(format!("glucose-plugins-liste-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&ici);
    std::fs::create_dir_all(&ici).expect("le dossier d'essai");
    let mut app = GlucoseApp::new();
    app.habiter(&ici);
    app.demander_les_plugins_installes();
    assert!(
        app.ui.question.is_none(),
        "aucun plugin : un mot, pas de liste"
    );
    let ancien = "a".repeat(40);
    let nouveau = "b".repeat(40);
    paquet("bg_panel #101018\n", &ancien)
        .installer(&app.disque.presets)
        .expect("installe");
    app.prendre_le_preset(
        Preset {
            nom: "nuit".into(),
            ..Preset::default()
        },
        "choisi".into(),
    );
    app.demander_les_plugins_installes();
    assert_eq!(question_de(&app).1, Etape::Gerer(vec!["nuit".into()]));
    app.repondre_a_la_question(Some(Reponse::Choix(0)));
    assert_eq!(question_de(&app).1, Etape::Un("nuit".into()));
    // Mettre à jour : la version arrivée prend la place.
    app.remplacer_le_plugin(paquet("bg_panel #000000\n", &nouveau), CHOISIR);
    let installes = plugins::installes(&app.disque.presets);
    assert_eq!(installes[0].empreinte, nouveau);
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains("mis à jour"), "{dit}");
    // La même empreinte : rien à poser.
    app.ui.question = None;
    app.montrer_la_mise_a_jour(paquet("bg_panel #000000\n", &nouveau));
    assert!(app.ui.question.is_none());
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(dit.contains(A_JOUR), "{dit}");
    // Retirer, celui qu'on porte : Glucose reprend.
    app.agir_sur_le_plugin("nuit", Reponse::Choix(1));
    assert!(plugins::installes(&app.disque.presets).is_empty());
    assert!(!app.disque.presets.join("nuit").exists());
    assert_eq!(app.disque.preset_choisi.nom, crate::presets::GLUCOSE);
    let _ = std::fs::remove_dir_all(&ici);
}
