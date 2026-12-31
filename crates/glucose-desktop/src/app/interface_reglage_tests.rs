//! Le réglage de l'interface neuve (fiche 708) : retenu, éteint d'origine, à deux touchers.

use super::*;

fn lancee(d: &Path) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.retrouver_les_reglages(d.to_path_buf());
    app
}

#[test]
fn neuve_708_le_choix_revient_au_lancement() {
    let d = crate::epreuve::Dossier::nouveau("neuve-708");
    let mut app = lancee(&d);
    assert!(app.ui.neuve.is_none(), "éteinte d'origine");
    app.repondre_aux_essais(crate::ui::question::Reponse::Choix(0));
    assert!(app.ui.neuve.is_some(), "tout de suite");
    let mut autre = lancee(&d);
    assert!(autre.ui.neuve.is_some());
    autre.executer(Commande::InterfaceNeuve);
    assert!(autre.ui.neuve.is_none());
    assert!(lancee(&d).ui.neuve.is_none());
    for ecrit in ["", "Neuve ?", "oui"] {
        std::fs::write(d.join(FICHIER), ecrit).unwrap();
        assert!(!neuve_retenue(&d), "{ecrit:?}");
    }
    assert!(!neuve_retenue(Path::new("")));
}

#[test]
fn neuve_708_le_nom_est_celui_du_fichier() {
    assert_eq!(
        nom_court(Some(Path::new("/a/Un week-end.glucose"))),
        "Un week-end"
    );
    assert_eq!(nom_court(None), "Document");
}

/// Un texte qu'on écrit se défait aussi : « Annuler » reste allumé.
#[test]
fn neuve_708_annuler_s_allume_quand_il_y_a_quelque_chose_a_defaire() {
    let mut app = GlucoseApp::new();
    app.basculer_l_interface();
    let defaire = |app: &mut GlucoseApp| {
        app.suivre_l_interface_neuve();
        app.ui.neuve.as_ref().expect("allumée").defaire
    };
    assert_eq!(defaire(&mut app), app.s_applique(Commande::Annuler));
    let tableau = app.store.project.active_board_id.clone();
    let texte = glucose_core::types::Annotation::text("t", 0.0, 0.0, "Bonjour");
    app.store.add_annotation(&tableau, texte);
    assert!(defaire(&mut app));
    app.ui.au_passe = true;
    assert!(!defaire(&mut app));
}

/// **Le tableau se nomme quand il y en a plusieurs**, et le nom suit celui qu'on ouvre ; la bande se redessine.
#[test]
fn neuve_708_le_tableau_se_nomme_s_il_y_en_a_plusieurs() {
    let mut app = GlucoseApp::new();
    app.basculer_l_interface();
    let nomme = |app: &mut GlucoseApp, etroite: bool| {
        app.ui.neuve.as_mut().expect("allumée").etroite = etroite;
        app.suivre_l_interface_neuve();
        app.ui.neuve.as_ref().expect("allumée").tableau.clone()
    };
    assert_eq!(nomme(&mut app, true), None, "un seul : rien");
    let premier = app.store.project.active_board_id.clone();
    let nom_du_premier = app.store.active_board().expect("ouvert").name.clone();
    app.store.add_board("Voyage");
    let dit = nomme(&mut app, true).expect("il y en a deux");
    assert_eq!(dit, app.store.active_board().expect("ouvert").name);
    app.store.set_active_board_id(premier);
    assert_eq!(nomme(&mut app, true), Some(nom_du_premier));
    assert_eq!(
        nomme(&mut app, false),
        None,
        "large : les onglets le disent"
    );
}
