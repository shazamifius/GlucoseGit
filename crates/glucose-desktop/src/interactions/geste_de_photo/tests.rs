//! Une photo se tourne, se recadre et s'efface sans clavier (fiche 654).

use super::*;
use crate::interactions::resize::tests::{app, drag_by, image_box, press_handle, with_image};
use crate::interactions::resize::Geste;
use glucose_core::resize::Handle;

fn choisie() -> GlucoseApp {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0, 200.0, 100.0);
    app.store.clear_selection();
    app.store.select_image("I1".to_string(), false);
    app
}

fn image(app: &GlucoseApp) -> glucose_core::types::BoardImage {
    let board = app.store.project.active_board_id.clone();
    app.store.image(&board, "I1").expect("I1").clone()
}

/// **Quatre quarts de tour rendent l'angle**, et chacun s'annule seul.
#[test]
fn test_654_un_quart_de_tour() {
    let mut app = choisie();
    app.tourner_d_un_quart();
    assert!((image(&app).rotation - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
    for _ in 0..3 {
        app.tourner_d_un_quart();
    }
    assert!(image(&app).rotation.abs() < 1e-9, "un tour entier");
    app.store.undo();
    assert!(image(&app).rotation.abs() > 1.0, "un seul quart défait");
}

/// **Armé, un côté recadre sans `Alt`** ; désarmé, ou un autre choix fait, il change la taille.
#[test]
fn test_654_un_cote_recadre_quand_le_menu_l_a_arme() {
    let mut app = choisie();
    let boite = image_box(&app, "I1");
    app.armer_la_photo(GesteDePhoto::Recadrer);
    press_handle(&mut app, boite, Handle::Right);
    let geste = |app: &GlucoseApp| app.resize_session.as_ref().map(|s| s.geste);
    assert_eq!(geste(&app), Some(Geste::Recadrer));
    drag_by(&mut app, -50.0, 0.0, 5);
    app.finish_resize();
    assert!(!image(&app).crop.est_entier(), "la photo est recadrée");

    app.store.clear_selection();
    assert_eq!(app.geste_arme(), None, "plus choisie, plus armée");
    app.une_image_sans_fenetre((800, 600));
    app.store.select_image("I1".to_string(), false);
    assert_eq!(app.geste_arme(), None, "rechoisie, elle ne se réarme pas");
    app.armer_la_photo(GesteDePhoto::Recadrer);
    app.armer_la_photo(GesteDePhoto::Recadrer);
    assert_eq!(app.geste_arme(), None, "le menu le désarme aussi");
}

/// **Armée, l'opacité se règle au doigt** : glisser vers la gauche efface la photo sans la déplacer ;
/// désarmée, le même geste la déplace sans l'effacer.
#[test]
fn test_654_l_opacite_se_regle_au_doigt() {
    use winit::event::{DeviceId, Touch, TouchPhase};
    for arme in [true, false] {
        let mut app = choisie();
        if arme {
            app.armer_la_photo(GesteDePhoto::Opacite);
        }
        let avant = image(&app);
        let (x, y) = app.store.viewport().vers_l_ecran((avant.x, avant.y));
        let mut doigt = |phase, x: f64| {
            app.toucher(&Touch {
                device_id: DeviceId::dummy(),
                phase,
                location: winit::dpi::PhysicalPosition::new(x, y),
                force: None,
                id: 1,
            });
        };
        doigt(TouchPhase::Started, x);
        for k in 1..=5 {
            doigt(TouchPhase::Moved, x - 16.0 * f64::from(k));
        }
        doigt(TouchPhase::Ended, x - 80.0);
        let apres = image(&app);
        assert_eq!(
            apres.opacite < avant.opacite,
            arme,
            "l'opacité, armée = {arme}"
        );
        assert_eq!(apres.x < avant.x, !arme, "la place, armée = {arme}");
    }
}

const ENTIERE: &str = "Les autres gardent la photo entière.";

/// Tire le côté droit de la photo, armée ou non pour ce geste ; rend ce que l'écran dit ensuite.
fn tirer_le_cote(app: &mut GlucoseApp, recadrer: bool) -> bool {
    app.ui.current_toast = None;
    app.ui.geste_de_photo = None;
    if recadrer {
        app.armer_la_photo(GesteDePhoto::Recadrer);
    }
    let boite = image_box(app, "I1");
    press_handle(app, boite, Handle::Right);
    drag_by(app, -30.0, 0.0, 5);
    app.finish_resize();
    app.ui.toast_message().is_some_and(|t| t.contains(ENTIERE))
}

/// **Recadrer dans un canevas partagé dit ce que les autres gardent, une fois** (fiche 706) : seul, rien ; en changeant la
/// taille, rien non plus.
#[test]
fn recadrer_706_la_photo_entiere_se_dit_une_fois_aux_autres() {
    let mut app = choisie();
    assert!(
        !tirer_le_cote(&mut app, true),
        "seul, personne n'en garde rien"
    );
    let mut app = choisie();
    assert!(app.store.partager_ce_canevas("a11"));
    assert!(!tirer_le_cote(&mut app, false), "une taille ne cache rien");
    assert!(tirer_le_cote(&mut app, true));
    assert!(
        image(&app).crop != Default::default(),
        "le cas n'est pas exercé"
    );
    assert!(!tirer_le_cote(&mut app, true), "une seule fois");
}
