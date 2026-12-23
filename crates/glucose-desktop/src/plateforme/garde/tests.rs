//! **La garde de la porte** (🐞 141, option A, fiche 376), dans le vrai Glucose sans fenêtre.

use crate::agents::publique::accords;
use crate::agents::Boite;
use crate::app::agents::Agents;
use crate::app::GlucoseApp;
use crate::interactions::question::tests::repondre;
use crate::ui::question::Reponse;
use std::sync::{Arc, Mutex, PoisonError};

/// **La porte ouverte est gardée, la notification la ferme** : ouvrir prend la garde ; « Fermer la
/// porte » touché dans la notification la ferme **sans attendre la boucle** — sous Android, elle
/// est en pause et n'entendrait pas le réveil (essayé au téléphone virtuel) : la porte est écrite
/// fermée et la garde part avant tout tour. Glucose range le reste au tour suivant, sans rendre
/// la garde deux fois. Rien demandé, rien fermé ; une demande ne sert qu'une fois.
#[test]
fn garde_376_la_porte_ouverte_est_gardee_et_la_notification_la_ferme() {
    let vus = Arc::new(Mutex::new(Vec::new()));
    let v = Arc::clone(&vus);
    super::installer(Box::new(move |ouverte| {
        v.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(ouverte);
    }));
    let vus = move || vus.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let d = crate::epreuve::Dossier::nouveau("garde-376");
    let mut app = GlucoseApp::new();
    app.disque.porte_publique = d.join(accords::FICHIER);
    app.lancement.agents = Agents::avec_la_boite(Boite::nouvelle(Arc::new(|| {})));
    // Un relais qui refuse : le lien réessaie, la porte reste ouverte.
    app.lancement.agents.relais = Some("http://127.0.0.1:9".into());
    app.montrer_la_porte_publique();
    repondre(&mut app, Reponse::Oui);
    assert!(app.lancement.agents.publique.is_some(), "ouverte");
    assert_eq!(vus(), [true], "la garde prise à l'ouverture");
    app.suivre_les_agents();
    assert!(
        app.lancement.agents.publique.is_some(),
        "rien demandé, rien fermé"
    );
    // Son dialogue reste ouvert quand on passe à l'appli de l'IA.
    app.montrer_la_porte_publique();
    let fichier = app.disque.porte_publique.clone();
    let ecrite_ouverte = || accords::charger(&fichier).map(|e| e.ouverte);
    assert_eq!(ecrite_ouverte(), Ok(true));
    super::demander_la_fermeture();
    // Aucun tour de boucle : la porte est déjà fermée.
    assert_eq!(ecrite_ouverte(), Ok(false), "fermée sans la boucle");
    assert_eq!(vus(), [true, false], "la garde rendue sans la boucle");
    // Le tour de la boucle à son retour : les agents, puis la porte (`entretenir`).
    app.suivre_les_agents();
    app.suivre_la_porte_publique();
    assert!(
        app.lancement.agents.publique.is_none(),
        "rangée par Glucose à son retour"
    );
    let dit = app.ui.question.as_ref().map(|(q, _)| q.texte.clone());
    assert!(
        dit.is_some_and(|t| t.starts_with("Fermée.")),
        "son dialogue resté ouvert se redit fermé"
    );
    app.ui.question = None;
    assert_eq!(vus(), [true, false], "la garde ne se rend pas deux fois");
    assert!(
        !super::fermeture_demandee(),
        "une demande ne sert qu'une fois"
    );
    // Rouverte puis fermée par le menu : la garde revient, puis part.
    app.montrer_la_porte_publique();
    repondre(&mut app, Reponse::Oui);
    app.montrer_la_porte_publique();
    repondre(&mut app, Reponse::Choix(2));
    assert!(
        app.lancement.agents.publique.is_none(),
        "fermée par le menu"
    );
    assert_eq!(ecrite_ouverte(), Ok(false));
    assert_eq!(vus(), [true, false, true, false], "le menu rend la garde");
    super::demander_la_fermeture();
    assert!(
        !super::fermeture_demandee(),
        "une notification restée là ne ferme rien de plus"
    );
}

/// Un fichier du dépôt, lu depuis ce crate.
fn lire(chemin: &str) -> String {
    let racine = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::fs::read_to_string(racine.join(chemin)).expect(chemin)
}

/// **Ce qu'Android doit savoir de la garde** : le manifeste déclare le service, son type
/// `specialUse` et sa raison, ses trois permissions, et le récepteur du bouton, fermé aux autres
/// applications ; chaque méthode que Rust appelle existe dans `MainActivity`, et la fonction que
/// Java appelle, Rust l'exporte sous son nom — un écart ne se verrait qu'au téléphone.
#[test]
fn garde_376_android_declare_la_garde_et_les_deux_bords_se_repondent() {
    let manifeste = lire("android/app/src/main/AndroidManifest.xml");
    for attendu in [
        "android.permission.FOREGROUND_SERVICE\"",
        "android.permission.FOREGROUND_SERVICE_SPECIAL_USE\"",
        "android.permission.POST_NOTIFICATIONS\"",
        "android:name=\".PorteOuverte\"",
        "android:foregroundServiceType=\"specialUse\"",
        "android.app.PROPERTY_SPECIAL_USE_FGS_SUBTYPE",
        "android:name=\".FermerLaPorte\"\n            android:exported=\"false\"",
    ] {
        assert!(manifeste.contains(attendu), "le manifeste : {attendu}");
    }
    let activite = lire("android/app/src/main/java/com/glucose/app/MainActivity.java");
    let pont = lire("crates/glucose-android/src/garde.rs");
    for methode in ["ouvrirLaGarde", "fermerLaGarde"] {
        assert!(
            pont.contains(&format!("jni_str!(\"{methode}\")")),
            "Rust appelle {methode}"
        );
        assert!(
            activite.contains(&format!("public void {methode}()")),
            "MainActivity.{methode}"
        );
    }
    assert!(activite.contains("static native void recevoirLaPorteFermee();"));
    assert!(pont.contains("fn Java_com_glucose_app_MainActivity_recevoirLaPorteFermee("));
    let service = lire("android/app/src/main/java/com/glucose/app/PorteOuverte.java");
    assert!(service.contains("FOREGROUND_SERVICE_TYPE_SPECIAL_USE"));
    assert!(service.contains("\"Fermer la porte\""));
}

/// **La garde ne vit que là où Glucose vit** (essayé au téléphone virtuel) : Glucose balayé des
/// applis récentes, Android relançait le service seul, dans un processus neuf, sans Glucose — la
/// notification disait la porte ouverte, et son bouton ne fermait rien. Le service part avec la
/// tâche (`stopWithTask`), et un service relancé sans que Glucose l'ait demandé dans ce processus
/// s'arrête aussitôt. Lu dans le texte Java : seul le téléphone l'éprouve.
#[test]
fn garde_376_la_garde_ne_survit_pas_a_glucose() {
    let manifeste = lire("android/app/src/main/AndroidManifest.xml");
    assert!(
        manifeste.contains("android:foregroundServiceType=\"specialUse\"\n            android:stopWithTask=\"true\""),
        "le service de la garde part avec la tâche"
    );
    let service = lire("android/app/src/main/java/com/glucose/app/PorteOuverte.java");
    assert!(
        service.contains(
            "startForeground(this, NUMERO, note, type);\n        // Après startForeground, jamais"
        ) && service.contains("if (!demandee) {\n            stopSelf();\n        }"),
        "un service relancé sans Glucose s'arrête, après startForeground (sinon il plante)"
    );
    let activite = lire("android/app/src/main/java/com/glucose/app/MainActivity.java");
    assert!(activite.contains(
        "PorteOuverte.demandee = true;\n            ContextCompat.startForegroundService"
    ));
    assert!(activite.contains("PorteOuverte.demandee = false;\n            stopService"));
}

/// **Glucose ne s'éclaircit pas quand il s'ouvre après une touche d'un vrai clavier** : Android posait son voile blanc sur la
/// vue qui a le focus, tout Glucose, jusqu'à sa fermeture. Lu dans le texte Java : seul le téléphone l'éprouve.
#[test]
fn garde_268_android_n_eclaircit_pas_la_vue_qui_a_le_focus() {
    let activite = lire("android/app/src/main/java/com/glucose/app/MainActivity.java");
    assert!(activite.contains("vue.setDefaultFocusHighlightEnabled(false);"));
}
