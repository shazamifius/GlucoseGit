use super::*;
use crate::app::essais_reglage::TEXTE_NU;
use crate::commandes::Commande;

/// Ce que la fenêtre des essais en dit.
fn dit_allume(app: &mut GlucoseApp) -> bool {
    app.montrer_les_essais(None);
    let (q, _) = app.ui.question.as_ref().expect("les essais");
    let le_mien = q.interrupteurs.iter().find(|(r, _)| *r == TEXTE_NU);
    le_mien.expect("sa rangée").1.allume
}

/// Des réglages, puis de la palette ; retenu au lancement suivant, dont la fenêtre le dit.
#[test]
fn texte_nu_670_se_choisit_et_revient_au_lancement() {
    let d = crate::epreuve::Dossier::nouveau("texte-nu-670");
    let mut app = GlucoseApp::new();
    app.retrouver_les_reglages(d.to_path_buf());
    assert!(!app.renderer.theme.texte_nu, "éteint d'origine");
    assert!(!dit_allume(&mut app));
    app.repondre_aux_essais(TEXTE_NU);
    assert!(app.renderer.theme.texte_nu);

    let mut autre = GlucoseApp::new();
    autre.retrouver_les_reglages(d.to_path_buf());
    assert!(autre.renderer.theme.texte_nu, "retenu");
    assert!(dit_allume(&mut autre));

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
