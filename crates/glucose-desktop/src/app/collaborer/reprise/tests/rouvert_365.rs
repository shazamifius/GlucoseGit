//! **🐞 365 — un document rouvert sans relancer Glucose revient dans sa salle.** Au téléphone, le 26/12 : quitté, rouvert cinq
//! secondes plus tard, il est resté vingt minutes seul, sans un mot.

use super::*;
use crate::ui::Synchro;

/// Le document partagé, quitté pour un document vierge : plus aucun partage.
fn quitte(d: &Path) -> (GlucoseApp, PathBuf) {
    let (mut app, chemin, _) = document_partage(d);
    image_suivante(&mut app);
    app.adopter_un_document_vierge();
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), None, "le document vierge n'est à personne");
    (app, chemin)
}

#[test]
fn revenir_365_rouvert_dans_la_meme_session_il_revient_dans_sa_salle() {
    let d = dossier("canevas-rouvert");
    let (mut app, chemin) = quitte(&d);

    app.open_from(chemin);
    app.suivre_le_canevas_partage();

    assert_eq!(entree(&app), Some(Entree::Revient));
    app.tenir_le_temoin();
    assert!(app.ui.synchro.is_some(), "la rangée des onglets le montre");
}

/// Le même document rouvert par-dessus lui-même.
#[test]
fn revenir_365_rouvert_sur_lui_meme_il_y_reste() {
    let d = dossier("canevas-rouvert-sur-lui");
    let (mut app, chemin, _) = document_partage(&d);
    image_suivante(&mut app);
    app.open_from(chemin);
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::Revient));
}

/// Une ouverture ne ramène que si l'on était dedans : « Quitter le partage » tient.
#[test]
fn revenir_365_quitte_a_la_main_il_reste_dehors() {
    let d = dossier("canevas-quitte-rouvert");
    let (mut app, chemin, _) = document_partage(&d);
    image_suivante(&mut app);
    app.laisser_le_canevas();
    app.quitter_le_canevas_partage();
    app.open_from(chemin);
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), None);
    assert_eq!(
        app.ui.synchro, None,
        "dehors, et il l'a voulu : rien à redire"
    );
}

/// Une ouverture qui rate laisse le partage en cours tel quel : ni coupé, ni recommencé.
#[test]
fn revenir_365_une_ouverture_ratee_ne_touche_pas_au_partage() {
    let d = dossier("canevas-ouverture-ratee");
    let (mut app, ..) = document_partage(&d);
    let avant = entree(&app);
    app.open_from(d.join("absent.glucose"));
    app.suivre_le_canevas_partage();
    assert!(avant.is_some());
    assert_eq!(entree(&app), avant);
}

/// Rien ne peut l'y ramener : c'est dit à l'écran.
#[test]
fn revenir_365_pas_revenu_se_dit() {
    let d = dossier("canevas-pas-revenu");
    let (mut app, chemin) = quitte(&d);
    app.lancement.agents.boite = None;
    app.open_from(chemin);
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), None);
    let dit = app.ui.toast_message().expect("rien à l'écran");
    assert!(dit.contains("n'a pas pu revenir dans le partage"), "{dit}");
    // Le message passe ; le mot reste, tant qu'il n'y est pas.
    assert_eq!(app.ui.synchro, Some(Synchro::Dehors));
}

/// Le mot suit le document qu'on regarde, et le souvenir : ni sur un document sans salle, ni sur une salle oubliée.
#[test]
fn revenir_365_hors_du_partage_ne_se_dit_que_de_lui() {
    let d = dossier("canevas-hors-du-partage");
    let (mut app, chemin) = quitte(&d);
    assert_eq!(app.ui.synchro, None, "un document vierge n'a pas de salle");
    app.lancement.agents.boite = None;
    app.open_from(chemin.clone());
    app.suivre_le_canevas_partage();
    assert_eq!(app.ui.synchro, Some(Synchro::Dehors));
    app.oublier_la_salle(&chemin);
    app.suivre_le_canevas_partage();
    assert_eq!(app.ui.synchro, None, "sa salle est oubliée");
}

/// Qui attend la base d'un code qu'il vient de donner l'attend encore : rouvrir un document ne l'en détourne pas.
#[test]
fn revenir_365_rejoindre_passe_devant() {
    let d = dossier("canevas-rejoindre-devant");
    let (mut app, chemin) = quitte(&d);
    app.commencer_a_rejoindre(Code::neuf([9; 32]));
    app.open_from(chemin);
    app.suivre_le_canevas_partage();
    assert_eq!(entree(&app), Some(Entree::AttendLaBase));
}
