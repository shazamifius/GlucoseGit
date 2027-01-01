use super::*;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::types::{Annotation, CanvasFolder};

/// Une application sans rien, et un dossier où l'on peut entrer.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    let f = CanvasFolder::new("f", "dossier", "");
    app.store.create_folder_with_content(&b, f, Vec::new());
    app.store.clear_selection();
    app.suivre_le_retour();
    app
}

fn entrer(app: &mut GlucoseApp) {
    app.store.try_enter_folder("f").expect("un dossier");
}

/// Tout ce que les retours referment, jusqu'à celui qui quitterait.
fn tous(app: &mut GlucoseApp) -> Vec<Ouvert> {
    let mut vus = Vec::new();
    while let Some(o) = app.revenir_d_un_cran() {
        vus.push(o);
        assert!(vus.len() < 40, "un retour qui ne referme rien : {vus:?}");
    }
    vus
}

/// **Le plus récent d'abord, un à la fois** : chaque chose qu'on ouvre se referme avant celle d'avant,
/// dans un ordre comme dans l'autre ; le dossier se quitte en dernier, où qu'on l'ait ouvert.
#[test]
fn retour_249_le_plus_recent_d_abord_un_a_la_fois() {
    type Ouvrir = fn(&mut GlucoseApp);
    let ouvrir: [(Ouvert, Ouvrir); 9] = [
        (Ouvert::Niveau(1), entrer),
        (Ouvert::Tiroir(TabId::Pomodoro), |a| {
            a.dock_manager.toggle_tab(TabId::Pomodoro);
        }),
        (Ouvert::Tiroir(TabId::Organize), |a| {
            a.dock_manager.toggle_tab(TabId::Organize);
        }),
        (Ouvert::Mot, |a| a.allumer_le_mot("mer")),
        (Ouvert::Rail, |a| a.ui.rail.ouvert = true),
        (Ouvert::Outil, |a| a.ui.active_tool = ActiveTool::Text),
        (Ouvert::Frise, GlucoseApp::basculer_la_frise),
        (Ouvert::Menu, |a| a.ui.context_menu_at = Some((9.0, 9.0))),
        (Ouvert::Clavier, |a| {
            a.demander(Question::default(), Suite::OuvrirLaTuile("/x".into()));
        }),
    ];
    for a_l_envers in [false, true] {
        let mut app = app();
        let mut ordre: Vec<_> = ouvrir.iter().collect();
        if a_l_envers {
            ordre.reverse();
        }
        for (_, f) in &ordre {
            f(&mut app);
            app.suivre_le_retour();
        }
        let mut attendu: Vec<Ouvert> = ordre.iter().rev().map(|(o, _)| *o).collect();
        attendu.sort_by_key(|o| *o == Ouvert::Niveau(1));
        assert_eq!(tous(&mut app), attendu);
        assert_eq!(app.store.folder_stack.len(), 0, "revenu à la racine");
        assert_eq!(app.revenir_d_un_cran(), None, "rien d'ouvert : il quitte");
    }
}

/// Le mode zen cache l'interface, menu compris : le retour en sort.
#[test]
fn retour_249_le_mode_zen_se_quitte() {
    let mut app = app();
    app.basculer_le_mode_zen();
    assert_eq!(tous(&mut app), [Ouvert::Zen]);
    assert!(!app.ui.zen);
}

/// **Un texte qu'on écrit se garde** : le retour le valide, lâche le choix, puis quitte.
#[test]
fn retour_249_un_texte_en_cours_se_garde() {
    let mut app = app();
    app.ui.active_tool = ActiveTool::Text;
    assert!(app.place_with_tool(4000.0, 4000.0));
    app.apply_text_command(
        crate::interactions::text_edit::keys::Command::Insert("gardé".into()),
        false,
    );
    app.suivre_le_retour();
    assert_eq!(tous(&mut app), [Ouvert::Clavier, Ouvert::Choix]);
    let b = app.store.active_board().expect("ici");
    let garde = |a: &Annotation| matches!(a, Annotation::Text { text, .. } if text == "gardé");
    assert!(b.annotations.iter().any(garde));
}

/// **Une question qui protège des données reçoit la réponse qui ne perd rien.**
#[test]
fn retour_249_une_question_recoit_la_reponse_qui_ne_perd_rien() {
    let mut app = app();
    crate::persist::close::tests::rien_ne_s_ecrit(&mut app);
    app.fermer_puis(crate::persist::close::Apres::Quitter);
    let (q, _) = app.ui.question.as_ref().expect("la question");
    assert!(q.choix.iter().any(|(_, r)| *r == Reponse::Annuler));
    let avant = app.store.project.clone();
    app.revenir_d_un_cran();
    assert!(app.ui.question.is_none() && !app.ui.fermer_la_fenetre);
    assert_eq!(app.store.project, avant);
}

/// **Android sait d'avance** si Glucose prendra le retour, et ne l'entend que quand cela change ; un
/// retour venu de lui referme au tour suivant.
#[test]
fn retour_249_android_sait_d_avance_si_le_retour_se_prend() {
    use std::sync::{Arc, Mutex};
    let dits = Arc::new(Mutex::new(Vec::new()));
    let ici = Arc::clone(&dits);
    let fil = std::thread::current().id();
    retour::installer(Box::new(move |oui| {
        if std::thread::current().id() == fil {
            ici.lock().expect("la liste").push(oui);
        }
    }));
    let mut app = app();
    app.suivre_le_retour();
    app.ui.rail.ouvert = true;
    app.suivre_le_retour();
    app.suivre_le_retour();
    retour::recevoir();
    app.suivre_le_retour();
    assert!(!app.ui.rail.ouvert, "refermé");
    assert_eq!(*dits.lock().expect("la liste"), [false, true, false]);
}

/// **Un tiroir fermé pendant qu'on y écrit** ne retient pas le retour : Échap ne va plus à son champ,
/// et Glucose ne se quittait plus.
#[test]
fn retour_249_un_champ_dont_le_tiroir_s_est_ferme_ne_retient_rien() {
    let mut app = app();
    app.dock_manager.toggle_tab(TabId::Discussion);
    app.dock_manager.discussion.tape = true;
    app.suivre_le_retour();
    assert!(app.toucher.retour.ouverts.contains(&Ouvert::Clavier));
    app.dock_manager.dismiss_tab(TabId::Discussion);
    assert_eq!(tous(&mut app), []);
}
