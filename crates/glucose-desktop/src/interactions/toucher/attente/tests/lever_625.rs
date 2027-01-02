//! 🐞 625 — **au téléphone, un bouton agit quand le doigt se lève dessus, sans avoir glissé** : un pouce posé sur « Supprimer » pour
//! faire défiler supprimait.

use crate::app::GlucoseApp;
use crate::ui::neuve::{panneau, rangee};
use crate::ui::onglets::MenuDesOnglets;
use glucose_core::types::Annotation;
use winit::event::TouchPhase::{Ended, Moved, Started};

/// Un texte choisi, dans l'interface neuve d'un téléphone.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["welcome-card"]);
    app.store
        .add_annotation(&b, Annotation::text("t", 40.0, 200.0, "un texte"));
    app.store.select_annotation("t".into(), false);
    app.basculer_l_interface();
    app.ui.current_toast = None;
    app.ui.au_doigt = true;
    image(&mut app);
    app
}

fn image(app: &mut GlucoseApp) {
    let ecran = app.taille_de_la_fenetre();
    crate::ui::neuve::decider(&mut app.ui, &app.renderer.typography, &app.store, ecran);
    app.suivre_l_interface_neuve();
}

fn case(app: &GlucoseApp, mot: &str) -> (f64, f64) {
    let ecran = app.taille_de_la_fenetre();
    let r =
        rangee::placer(&app.store, &app.ui, &app.renderer.typography, ecran).expect("la rangée");
    let b = r.cases.iter().find(|c| c.mot == mot).expect(mot).boite;
    (f64::from(b.0 + b.2 / 2.0), f64::from(b.1 + b.3 / 2.0))
}

fn textes(app: &GlucoseApp) -> usize {
    app.store.active_board().map_or(0, |b| b.annotations.len())
}

#[test]
fn lever_625_glisser_depuis_supprimer_ne_supprime_pas() {
    for part in [(0.0, -200.0), (150.0, 0.0)] {
        let mut app = app();
        let (x, y) = case(&app, "Supprimer");
        app.un_doigt(1, Started, (x, y));
        assert_eq!(textes(&app), 1, "rien au poser");
        app.un_doigt(1, Moved, (x + part.0, y + part.1));
        app.un_doigt(1, Ended, (x + part.0, y + part.1));
        assert_eq!(textes(&app), 1, "glissé, il ne presse rien");
        // Revenu sur le bouton après avoir glissé : ce n'est plus un toucher.
        app.un_doigt(1, Started, (x, y));
        app.un_doigt(1, Moved, (x, y - 200.0));
        app.un_doigt(1, Ended, (x, y));
        assert_eq!(textes(&app), 1);
    }
}

#[test]
fn lever_625_leve_sur_place_le_bouton_agit() {
    let mut app = app();
    let ici = case(&app, "Supprimer");
    app.un_doigt(1, Started, ici);
    app.un_doigt(1, Moved, (ici.0 + 2.0, ici.1 - 2.0));
    app.un_doigt(1, Ended, (ici.0 + 2.0, ici.1 - 2.0));
    assert_eq!(textes(&app), 0, "un doigt qui tremble touche");
}

/// Tenu, puis levé sans avoir bougé, il agit encore ; un second doigt l'annule.
#[test]
fn lever_625_tenir_n_y_change_rien_un_second_doigt_oui() {
    let mut app = app();
    let ici = case(&app, "Supprimer");
    app.un_doigt(1, Started, ici);
    app.toucher.appui.as_mut().expect("un appui").echeance = std::time::Instant::now();
    app.attente_de_l_appui();
    app.attente_de_l_appui();
    assert_eq!(textes(&app), 1);
    app.un_doigt(1, Ended, ici);
    assert_eq!(textes(&app), 0, "levé dessus");

    let mut app = self::app();
    app.un_doigt(1, Started, ici);
    app.un_doigt(2, Started, (ici.0 + 300.0, ici.1 - 300.0));
    app.un_doigt(2, Ended, (ici.0 + 300.0, ici.1 - 300.0));
    app.un_doigt(1, Ended, ici);
    assert_eq!(textes(&app), 1, "deux doigts ne pressent rien");
}

/// La feuille du nom : la parcourir du doigt ne fait aucune de ses lignes, et la laisse ouverte.
#[test]
fn lever_625_glisser_sur_une_feuille_ne_fait_rien() {
    let mut app = app();
    app.ouvrir_le_menu_du_nom();
    let ecran = app.taille_de_la_fenetre();
    let menu = app.ui.onglets.menu.clone();
    assert!(matches!(menu, Some(MenuDesOnglets::Document(_))));
    let p = panneau::placer(&app.store, &app.ui, menu.as_ref(), ecran).expect("la feuille");
    let (x, y, l, h) = p.boite;
    for k in 1..8 {
        let ici = (f64::from(x + l / 2.0), f64::from(y + h * k as f32 / 8.0));
        app.un_doigt(1, Started, ici);
        app.un_doigt(1, Moved, (ici.0, ici.1 + 60.0));
        app.un_doigt(1, Ended, (ici.0, ici.1 + 60.0));
        assert!(app.ui.onglets.menu == menu && app.ui.question.is_none());
    }
}

/// Ce qui est sous un doigt ne dépend pas d'où la main était avant : après un toucher sur la rangée, deux doigts hors du texte
/// validaient encore la saisie.
#[test]
fn lever_625_le_dernier_bouton_touche_ne_couvre_pas_le_canevas() {
    let mut app = app();
    let la = case(&app, "Supprimer");
    app.mouse_pos = la;
    assert!(app.un_morceau_sous(la));
    assert!(!app.un_morceau_sous((la.0, la.1 - 300.0)));
}

/// Le menu de l'appui long, dans les deux interfaces : le parcourir du doigt ne fait rien, et le laisse ouvert.
#[test]
fn lever_625_glisser_sur_le_menu_ne_fait_rien() {
    for neuve in [true, false] {
        let mut app = app();
        if !neuve {
            app.basculer_l_interface();
            app.ui.current_toast = None;
        }
        let pas = app.store.undo_depth();
        app.mouse_pos = (300.0, 300.0);
        app.ouvrir_le_menu_au_doigt();
        let ouvert = app.ui.context_menu_at;
        for k in 1..6 {
            let ici = (330.0, 300.0 + 24.0 * f64::from(k));
            app.un_doigt(1, Started, ici);
            app.un_doigt(1, Moved, (ici.0, ici.1 + 60.0));
            app.un_doigt(1, Ended, (ici.0, ici.1 + 60.0));
            assert_eq!(app.ui.context_menu_at, ouvert, "neuve : {neuve}");
        }
        assert!(app.ui.question.is_none() && app.editing_session.is_none());
        assert_eq!(app.store.undo_depth(), pas);
    }
}

/// 🐞 679 — **le pouce sur un bouton, l'index sur le canevas : ils pincent.** La vue suit les deux, le bloc choisi ne bouge pas, rien ne
/// se presse ; et sans avoir bougé, ils n'annulent rien.
#[test]
fn pincer_679_le_pouce_sur_la_rangee() {
    for glisse_d_abord in [false, true] {
        let mut app = app();
        let pouce = case(&app, "Supprimer");
        let index = (60.0, 220.0);
        let (vue, pas) = (app.store.viewport(), app.store.undo_depth());
        app.un_doigt(1, Started, pouce);
        if glisse_d_abord {
            app.un_doigt(1, Moved, (pouce.0, pouce.1 - 60.0));
        }
        app.un_doigt(2, Started, index);
        app.un_doigt(2, Moved, (index.0 - 30.0, index.1 - 90.0));
        app.un_doigt(2, Moved, (index.0 - 50.0, index.1 - 180.0));
        let attendue = app
            .toucher
            .attente
            .take()
            .expect("les deux doigts mènent la vue");
        assert!(attendue.echelle > 1.05, "{attendue:?}");
        app.un_doigt(2, Ended, (index.0 - 50.0, index.1 - 180.0));
        app.un_doigt(1, Ended, pouce);
        assert_eq!(
            app.store.undo_depth(),
            pas,
            "rien n'a bougé, rien ne s'annule"
        );
        assert_eq!(textes(&app), 1);
        assert_eq!(app.store.viewport(), vue, "la vue ne part qu'à l'image");
        assert!(!app.un_doigt_est_pose());

        // Deux doigts posés puis levés : ni pression, ni annulation.
        app.un_doigt(1, Started, pouce);
        app.un_doigt(2, Started, index);
        app.un_doigt(2, Ended, index);
        app.un_doigt(1, Ended, pouce);
        assert_eq!((textes(&app), app.store.undo_depth()), (1, pas));
    }
}
