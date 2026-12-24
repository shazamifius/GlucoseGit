//! PARTAGE-4 — reprendre son rideau, dans l'application : ce qui attend, ce qui se dit, ce que le disque garde.

use super::super::partager_tests::{
    a_qui, dans_mon_rideau, ici, la_salle_numerote, repondre, MONTRER, REPRENDRE,
};
use super::super::tests::cliquer;
use super::*;
use crate::ui::rideaux::Geste;
use glucose_core::types::Annotation;

/// Mon rideau, montré, avec un mot ; la salle le sait.
fn montre() -> GlucoseApp {
    let mut app = dans_mon_rideau(true);
    repondre(&mut app, MONTRER);
    let t = ici(&app);
    app.store
        .add_annotation(&t, Annotation::text("mot", 0.0, 0.0, "vu"));
    la_salle_numerote(&mut app);
    app
}

fn mots(app: &GlucoseApp) -> usize {
    app.store.active_board().unwrap().annotations.len()
}

fn ecrire(app: &mut GlucoseApp) {
    let t = ici(app);
    let n = mots(app);
    app.store
        .add_annotation(&t, Annotation::text(format!("n{n}"), 0.0, 0.0, "neuf"));
}

/// **Demandé, le rideau ne se lit plus que** ; la salle répond : il se ferme, on y est encore, on y écrit, et une phrase le
/// dit, une fois.
#[test]
fn partager_4_un_rideau_repris_attend_la_salle_en_lecture_seule() {
    let mut app = montre();
    repondre(&mut app, REPRENDRE);
    assert_eq!(a_qui(&app), Some(Ouverture::Montre), "pas encore");
    assert!(app.ui.reprise_attendue);
    let texte = crate::ui::UiAction::SelectTool(crate::ui::ActiveTool::Text);
    assert!(crate::ui::boutons::eteint(&app.ui, &texte));
    ecrire(&mut app);
    assert_eq!(mots(&app), 1, "rien ne s'y écrit");
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(dit.contains("tu ne peux pas y écrire"), "{dit}");
    la_salle_numerote(&mut app);
    assert_eq!(a_qui(&app), Some(Ouverture::MoiSeul));
    assert!(!app.ui.reprise_attendue);
    assert_eq!(
        app.dire_les_rideaux().as_deref(),
        Some(REPRIS),
        "sans « refermé »"
    );
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
    ecrire(&mut app);
    assert_eq!(mots(&app), 2);
}

/// **Relié, l'attente se tait une seconde**, puis se dit une fois ; la boucle se réveille pour elle.
#[test]
fn partager_4_l_attente_ne_se_dit_qu_au_dela_d_une_seconde() {
    let mut app = montre();
    assert_eq!(app.attente_d_une_reprise(), None);
    repondre(&mut app, REPRENDRE);
    assert_eq!(app.dire_les_rideaux(), None);
    let ms = app.attente_d_une_reprise().expect("un réveil");
    assert!((1..=1001).contains(&ms), "{ms}");
    let attendue = &mut app.lancement.agents.reprises[0];
    attendue.depuis = attendue.depuis.checked_sub(PATIENCE).expect("une seconde");
    assert_eq!(app.dire_les_rideaux().as_deref(), Some(IL_ATTEND));
    assert_eq!(app.dire_les_rideaux(), None, "une fois");
    assert_eq!(app.attente_d_une_reprise(), None, "plus rien à dire");
}

/// **Sans réseau** : cela se dit aussitôt ; la languette propose de le laisser ouvert, et `Ctrl+Z` aussi y renonce.
#[test]
fn partager_4_sans_reseau_la_reprise_se_demande_et_se_retire() {
    let mut app = montre();
    app.store.relier_a_la_salle(false);
    repondre(&mut app, REPRENDRE);
    assert_eq!(app.dire_les_rideaux().as_deref(), Some(PLUS_TARD));
    // Entrée le laisse se reprendre.
    cliquer(&mut app, &Geste::Partager);
    let (q, _) = app.ui.question.as_ref().expect("la question");
    let entree = q.choix[q.focus].1;
    app.repondre_a_la_question(Some(entree));
    assert!(app.store.reprise_demandee(&ici(&app)));
    repondre(&mut app, Reponse::Oui);
    assert!(!app.store.reprise_demandee(&ici(&app)));
    repondre(&mut app, REPRENDRE);
    app.annuler();
    assert!(!app.store.reprise_demandee(&ici(&app)));
    app.dire_les_rideaux();
    assert!(app.lancement.agents.reprises.is_empty());
    ecrire(&mut app);
    assert_eq!(mots(&app), 2, "il s'écrit de nouveau");
}

/// **Demandée par `Ctrl+Z`**, la reprise se dit comme par la languette : elle attend, puis elle est faite.
#[test]
fn partager_4_la_reprise_demandee_par_ctrl_z_se_dit() {
    let mut app = montre();
    app.store.relier_a_la_salle(false);
    // Son mot d'abord, puis l'ouverture.
    app.annuler();
    app.annuler();
    assert!(app.store.reprise_demandee(&ici(&app)));
    assert_eq!(app.dire_les_rideaux().as_deref(), Some(PLUS_TARD));
    app.store.relier_a_la_salle(true);
    la_salle_numerote(&mut app);
    assert_eq!(app.dire_les_rideaux().as_deref(), Some(REPRIS));
}

/// **La demande partie ne se retire plus**, et `Ctrl+Z` après la reprise ne le rouvre pas : chacun le dit.
#[test]
fn partager_4_trop_tard_pour_renoncer_se_dit() {
    let mut app = montre();
    repondre(&mut app, REPRENDRE);
    app.store.partager_les_gestes();
    let partis = app.store.prendre_les_sortants();
    assert!(!partis.is_empty(), "elle est en route");
    repondre(&mut app, Reponse::Oui);
    assert!(app.store.reprise_demandee(&ici(&app)));
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(dit.contains("attend d'être repris"), "{dit}");

    let mut app = montre();
    repondre(&mut app, REPRENDRE);
    la_salle_numerote(&mut app);
    app.dire_les_rideaux();
    app.annuler();
    assert_eq!(a_qui(&app), Some(Ouverture::MoiSeul));
    let dit = app.dire_les_rideaux().expect("il l'apprend");
    assert!(dit.contains("Ctrl+Z ne le rouvre pas"), "{dit}");
}
