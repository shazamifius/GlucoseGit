use super::*;
use crate::app::essais_reglage::{LUMIERE_DE_LOIN, TEXTE_NU, TOUT_ETEINDRE};

/// Ce que la fenêtre des essais en dit ; rien, si sa rangée n'y est pas.
fn dite(app: &mut GlucoseApp) -> Option<bool> {
    app.montrer_les_essais(None);
    let (q, _) = app.ui.question.as_ref().expect("les essais");
    let sienne = q.interrupteurs.iter().find(|(r, _)| *r == LUMIERE_DE_LOIN);
    sienne.map(|(_, i)| i.allume)
}

/// L'allumer met les textes à nu ; le lancement suivant s'en souvient ; le papier revenu l'éteint, et « hier » aussi.
#[test]
fn lumiere_675_s_allume_avec_les_textes_nus_et_revient_au_lancement() {
    let d = crate::epreuve::Dossier::nouveau("lumiere-675");
    let mut app = GlucoseApp::new();
    app.retrouver_les_reglages(d.to_path_buf());
    assert_eq!(dite(&mut app), Some(false), "éteinte d'origine");
    app.repondre_aux_essais(LUMIERE_DE_LOIN);
    assert!(app.renderer.theme.texte_nu && app.renderer.theme.eclaire());

    let mut autre = GlucoseApp::new();
    autre.retrouver_les_reglages(d.to_path_buf());
    assert!(autre.renderer.theme.eclaire(), "retenue");
    assert_eq!(dite(&mut autre), Some(true));
    autre.repondre_aux_essais(LUMIERE_DE_LOIN);
    assert!(!autre.renderer.theme.eclaire() && !retenue(&d));
    assert!(autre.renderer.theme.texte_nu, "les textes restent nus");

    autre.repondre_aux_essais(LUMIERE_DE_LOIN);
    autre.repondre_aux_essais(TEXTE_NU);
    assert_eq!(dite(&mut autre), Some(false), "sous un papier");
    autre.repondre_aux_essais(TEXTE_NU);
    assert_eq!(dite(&mut autre), Some(false), "elle ne revient pas seule");

    autre.repondre_aux_essais(LUMIERE_DE_LOIN);
    autre.repondre_aux_essais(TOUT_ETEINDRE);
    assert!(!autre.renderer.theme.texte_nu && !retenue(&d));
}

/// Un thème reposé en pleine session la garde, et ce que les tuiles retiennent se refait quand elle change.
#[test]
fn lumiere_675_un_theme_neuf_la_garde() {
    let mut app = GlucoseApp::new();
    let sans = app.renderer.theme.empreinte();
    app.poser_la_lumiere(true);
    app.appliquer_le_theme();
    assert!(app.renderer.theme.lumiere_de_loin);
    assert_ne!(app.renderer.theme.empreinte(), sans);
}

/// La carte perdue, le processeur dessine : il ne sait pas éclairer, et la rangée ne se montre pas.
#[test]
fn lumiere_675_sans_carte_graphique_elle_ne_se_propose_pas() {
    let mut app = GlucoseApp::new();
    app.lancement.sans_carte = true;
    assert_eq!(dite(&mut app), None);
}
