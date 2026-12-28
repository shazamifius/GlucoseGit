//! La question de la mise à jour, dessinée (POPUP-1) : sans veille, rien ne se télécharge
//! ni ne se lance — une application d'épreuve ne touche jamais au réseau.

use crate::app::GlucoseApp;
use crate::interactions::question::tests::repondre;
use crate::mise_a_jour::version::Version;
use crate::mise_a_jour::Proposition;
use crate::ui::question::{echappatoire, Question, Reponse, Suite};

pub(crate) fn proposition(notes: &str) -> Proposition {
    Proposition {
        version: Version::lire("9.9.9").expect("une version"),
        notes: notes.into(),
        url: String::new(),
        signature: String::new(),
    }
}

/// **La mise à jour se propose par la question dessinée** : « Installer » d'abord, « Plus
/// tard » pour Échap ; les notes s'y lisent. « Installer » la prépare et le dit.
#[test]
fn test_popup_1_la_mise_a_jour_se_propose_dessinee() {
    let mut app = GlucoseApp::new();
    app.proposer_si_neuve(proposition("Les popups se dessinent."));
    app.demander(Question::default(), Suite::Telemetrie);
    app.suivre_la_mise_a_jour();
    assert!(
        matches!(app.ui.question, Some((_, Suite::Telemetrie))),
        "elle attend que l'autre question soit partie"
    );
    app.ui.question = None;
    app.suivre_la_mise_a_jour();
    crate::interactions::question::tests::entree_n_y_fait_rien(&mut app);
    let Some((question, Suite::MiseAJour(p))) = &app.ui.question else {
        panic!("la question de la mise à jour");
    };
    assert_eq!(p.version, Version::lire("9.9.9").expect("une version"));
    assert!(question.texte.contains("9.9.9") && question.texte.contains("Les popups"));
    let libelles: Vec<&str> = question.choix.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(libelles, ["Installer", "Plus tard"]);
    assert_eq!(echappatoire(question), Some(Reponse::Annuler));

    repondre(&mut app, Reponse::Oui);
    let toast = app.ui.current_toast.as_ref().expect("elle le dit");
    assert!(toast.message.contains("téléchargement de Glucose 9.9.9"));
}

/// **« Plus tard » ne prépare rien** : aucun message, aucune question.
#[test]
fn test_popup_1_plus_tard_ne_prepare_rien() {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    app.proposer_si_neuve(proposition(""));
    app.suivre_la_mise_a_jour();
    repondre(&mut app, Reponse::Annuler);
    assert!(app.ui.question.is_none());
    assert!(app.ui.current_toast.is_none(), "rien ne se télécharge");
}

/// **Prête, elle ferme le document puis la fenêtre** ; sans veille — une épreuve —, rien ne
/// se ferme : il n'y a rien à installer.
#[test]
fn test_popup_1_prete_elle_ferme_la_fenetre() {
    let mut app = GlucoseApp::new();
    let installeur = std::path::Path::new("glucose-9.9.9.exe");
    app.installer(installeur);
    assert!(!app.ui.fermer_la_fenetre, "sans veille, rien à installer");
    app.relancer_pour_installer(installeur);
    assert!(
        app.ui.fermer_la_fenetre,
        "la relance partie, la fenêtre part"
    );
}

/// **Ce qu'Android dit de l'APK devient la voix de la mise à jour** (MAJ-ANDROID-1) : la
/// boucle relève la boîte aux lettres, et chaque état se dit en message.
#[test]
fn test_maj_android_1_ce_qu_android_dit_se_dit() {
    use crate::plateforme::installation::{recevoir, relever, tests::a_moi, Etat};
    let _tour = a_moi();
    let _ = relever();
    let mut app = GlucoseApp::new();
    recevoir(Etat::Echec("INSTALL_FAILED_UPDATE_INCOMPATIBLE".into()));
    app.suivre_la_mise_a_jour();
    let toast = app.ui.current_toast.as_ref().expect("elle le dit");
    assert!(toast
        .message
        .starts_with("Mise à jour : Android ne l'a pas installée"));
    assert!(toast.message.contains("INSTALL_FAILED_UPDATE_INCOMPATIBLE"));
    assert!(relever().is_empty(), "relevé une fois");
}

/// 🐞 312 — au téléphone, la question ne promet pas une réouverture qu'Android refuse.
#[test]
fn maj_312_la_question_ne_promet_que_ce_qui_arrive() {
    assert!(super::ce_qui_va_se_passer(false).ends_with("puis se rouvre."));
    let telephone = super::ce_qui_va_se_passer(true);
    assert!(telephone.contains("Rouvre-le") && !telephone.contains("se rouvre"));
}
