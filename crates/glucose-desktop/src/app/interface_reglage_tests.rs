//! Le réglage de l'interface neuve (fiche 708) : retenu, éteint d'origine, à deux touchers.

use super::*;
use crate::app::reglages::INTERFACE;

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
    app.repondre_aux_reglages(INTERFACE);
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
