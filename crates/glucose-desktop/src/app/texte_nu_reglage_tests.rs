use super::*;
use crate::commandes::Commande;

fn les_essais(app: &mut GlucoseApp) -> (String, Vec<String>) {
    app.montrer_les_essais(0);
    let (q, _) = app.ui.question.as_ref().expect("les essais");
    (
        q.texte.clone(),
        q.choix.iter().map(|(m, _)| m.clone()).collect(),
    )
}

/// Des réglages, puis de la palette ; retenu au lancement suivant, dont la fenêtre le dit.
#[test]
fn texte_nu_670_se_choisit_et_revient_au_lancement() {
    let d = crate::epreuve::Dossier::nouveau("texte-nu-670");
    let mut app = GlucoseApp::new();
    app.retrouver_les_reglages(d.to_path_buf());
    assert!(!app.renderer.theme.texte_nu, "éteint d'origine");
    let (dit, choix) = les_essais(&mut app);
    assert!(dit.contains("Le texte nu : éteint"), "{dit}");
    assert!(
        choix.iter().any(|m| m == "Essayer : le texte nu"),
        "{choix:?}"
    );
    app.repondre_aux_essais(crate::ui::question::Reponse::Choix(1));
    assert!(app.renderer.theme.texte_nu);

    let mut autre = GlucoseApp::new();
    autre.retrouver_les_reglages(d.to_path_buf());
    assert!(autre.renderer.theme.texte_nu, "retenu");
    let (dit, choix) = les_essais(&mut autre);
    assert!(dit.contains("Le texte nu : allumé"), "{dit}");
    assert!(
        choix.iter().any(|m| m == "Éteindre : le texte nu"),
        "{choix:?}"
    );

    autre.executer(Commande::TexteNu);
    assert!(!autre.renderer.theme.texte_nu);
    assert!(!retenu(&d));
}

/// **Un thème reposé en pleine session le garde** : un preset, la roue sur l'interface composent un thème neuf.
#[test]
fn texte_nu_670_un_theme_neuf_le_garde() {
    let mut app = GlucoseApp::new();
    app.poser_le_texte_nu(true);
    let avant = app.renderer.theme.empreinte();
    app.appliquer_le_theme();
    assert!(app.renderer.theme.texte_nu);
    assert_eq!(app.renderer.theme.empreinte(), avant);
    app.poser_le_texte_nu(false);
    assert_ne!(
        app.renderer.theme.empreinte(),
        avant,
        "ce que gardent les textures se refait"
    );
}
