//! « Revenir » touché du doigt : il défait le rangement, et n'ouvre rien d'autre.

use super::tests::{app, milieu_de_revenir, ranger, tableaux};
use super::*;
use std::time::Instant;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

fn doigt(app: &mut GlucoseApp, phase: TouchPhase, (x, y): (f64, f64)) {
    app.toucher(&Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id: 1,
    });
}

/// **Le doigt qui touche « Revenir » n'appuie sur rien d'autre**, même s'il reste : le bouton est parti sous lui, et le
/// menu du vide s'ouvrait à sa place. Il agit quand le doigt se lève (🐞 625).
#[test]
fn ranger_600_revenir_au_doigt_n_ouvre_pas_le_menu() {
    let mut app = app();
    let avant = tableaux(&app);
    ranger(&mut app);
    assert_ne!(tableaux(&app), avant, "rangé");
    let ecran = app.taille_de_la_fenetre();
    let ici = milieu_de_revenir(&app, ecran);
    doigt(&mut app, TouchPhase::Started, ici);
    assert_ne!(tableaux(&app), avant, "rien au poser");
    if let Some(appui) = &mut app.toucher.appui {
        (appui.echeance, appui.relu) = (Instant::now(), true);
    }
    assert_eq!(app.attente_de_l_appui(), None, "aucun appui n'attend");
    doigt(&mut app, TouchPhase::Ended, ici);
    assert_eq!(tableaux(&app), avant, "revenu");
    assert_eq!(app.ui.context_menu_at, None, "aucun menu");
}

/// **Une image longue n'allonge pas un toucher** : l'échéance passe pendant qu'elle se dessine, le doigt déjà levé et pas
/// encore lu. La boucle relit les doigts avant de décider ; celui qui tient toujours a bien appuyé.
#[test]
fn toucher_600_une_image_longue_n_allonge_pas_un_toucher() {
    for reste in [false, true] {
        let mut app = app();
        let ici = (300.0, 400.0);
        doigt(&mut app, TouchPhase::Started, ici);
        app.toucher.appui.as_mut().expect("il se décide").echeance = Instant::now();
        assert_eq!(app.attente_de_l_appui(), Some(0), "elle relit les doigts");
        if reste {
            assert_eq!(app.attente_de_l_appui(), None, "il tenait");
        }
        doigt(&mut app, TouchPhase::Ended, ici);
        assert_eq!(app.attente_de_l_appui(), None);
        assert_eq!(app.ui.context_menu_at, reste.then_some((300.0, 400.0)));
    }
}
