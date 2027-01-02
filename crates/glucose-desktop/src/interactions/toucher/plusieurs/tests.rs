//! GESTES-1 — les gestes à plusieurs doigts (fiche 58), joués sur le vrai [`GlucoseApp`] par
//! les mêmes évènements que `winit` livre sur un téléphone.

use super::{Bref, Instant};
use crate::app::GlucoseApp;
use glucose_core::types::BoardImage;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

fn doigt(app: &mut GlucoseApp, id: u64, phase: TouchPhase, (x, y): (f64, f64)) {
    app.toucher(&Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    });
}

/// Une application vide, et deux images — où chacune tombe à l'écran.
fn deux_images() -> (GlucoseApp, (f64, f64), (f64, f64)) {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        // La vue décalée : les images tombent au milieu de l'écran, loin de la barre.
        b.viewport.x = 400.0;
        b.viewport.y = 300.0;
    }
    app.store
        .add_image(&board, BoardImage::new("a", 0.0, 0.0, 100.0, 100.0));
    app.store
        .add_image(&board, BoardImage::new("b", 300.0, 0.0, 100.0, 100.0));
    app.store.clear_selection();
    let vp = app.store.viewport();
    let a = vp.vers_l_ecran((50.0, 50.0));
    let b = vp.vers_l_ecran((350.0, 50.0));
    (app, a, b)
}

/// L'appui long du doigt posé prend : son échéance est atteinte.
fn l_appui_prend(app: &mut GlucoseApp) {
    if let Some(appui) = &mut app.toucher.appui {
        appui.echeance = std::time::Instant::now();
        assert_eq!(app.attente_de_l_appui(), Some(0), "elle relit les doigts");
    }
    assert_eq!(app.attente_de_l_appui(), None, "l'appui a pris");
}

/// Des doigts touchés ensemble, sans bouger.
fn toucher_a(app: &mut GlucoseApp, n: u64) {
    let ou = |i: u64| (200.0 + 120.0 * i as f64, 500.0);
    for i in 0..n {
        doigt(app, 10 + i, TouchPhase::Started, ou(i));
    }
    for i in 0..n {
        doigt(app, 10 + i, TouchPhase::Ended, ou(i));
    }
}

/// **Deux doigts touchés annulent, trois rétablissent** — comme Procreate.
#[test]
fn test_gestes_1_deux_doigts_annulent_trois_retablissent() {
    let (mut app, ..) = deux_images();
    assert_eq!(app.store.active_board().unwrap().images.len(), 2);
    toucher_a(&mut app, 2);
    assert_eq!(
        app.store.active_board().unwrap().images.len(),
        1,
        "la dernière image posée est annulée"
    );
    toucher_a(&mut app, 3);
    assert_eq!(
        app.store.active_board().unwrap().images.len(),
        2,
        "et rétablie"
    );
}

/// **Deux doigts qui bougent pincent, et n'annulent rien** ; deux doigts qui tiennent au-delà
/// de l'appui long non plus.
#[test]
fn test_gestes_1_pincer_ou_tenir_n_annule_rien() {
    let (mut app, ..) = deux_images();
    doigt(&mut app, 1, TouchPhase::Started, (200.0, 500.0));
    doigt(&mut app, 2, TouchPhase::Started, (400.0, 500.0));
    doigt(&mut app, 2, TouchPhase::Moved, (480.0, 500.0));
    doigt(&mut app, 1, TouchPhase::Ended, (200.0, 500.0));
    doigt(&mut app, 2, TouchPhase::Ended, (480.0, 500.0));
    assert_eq!(app.store.active_board().unwrap().images.len(), 2, "pincé");

    doigt(&mut app, 1, TouchPhase::Started, (200.0, 500.0));
    doigt(&mut app, 2, TouchPhase::Started, (400.0, 500.0));
    if let Some(b) = &mut app.toucher.bref {
        b.debut -= crate::plateforme::doigt::appui_long();
    }
    doigt(&mut app, 1, TouchPhase::Ended, (200.0, 500.0));
    doigt(&mut app, 2, TouchPhase::Ended, (400.0, 500.0));
    assert_eq!(app.store.active_board().unwrap().images.len(), 2, "tenu");
}

/// **Appui long puis glisser : un rectangle de sélection** — les deux images, et aucun menu.
#[test]
fn test_gestes_1_appui_long_puis_glisser_trace_un_rectangle() {
    let (mut app, a, b) = deux_images();
    let depart = (a.0 - 80.0, a.1 - 80.0);
    doigt(&mut app, 1, TouchPhase::Started, depart);
    l_appui_prend(&mut app);
    doigt(&mut app, 1, TouchPhase::Moved, (b.0 + 80.0, b.1 + 80.0));
    assert!(app.selection_box.is_some(), "le rectangle se trace");
    doigt(&mut app, 1, TouchPhase::Ended, (b.0 + 80.0, b.1 + 80.0));
    let mut choisies = app.store.selected_image_ids.to_vec();
    choisies.sort();
    assert_eq!(choisies, ["a", "b"]);
    assert_eq!(app.ui.context_menu_at, None, "aucun menu");
}

/// **Appui long sur un nœud, puis un autre doigt touche l'autre : les deux sont choisis** — et
/// le doigt qui tient, levé, n'ouvre pas de menu. Un toucher sur le vide n'y change rien.
#[test]
fn test_gestes_1_un_doigt_tient_un_autre_ajoute() {
    let (mut app, a, b) = deux_images();
    doigt(&mut app, 1, TouchPhase::Started, a);
    l_appui_prend(&mut app);
    assert_eq!(app.store.selected_image_ids, ["a"]);
    doigt(&mut app, 2, TouchPhase::Started, b);
    doigt(&mut app, 2, TouchPhase::Ended, b);
    doigt(&mut app, 3, TouchPhase::Started, (b.0, b.1 + 400.0));
    doigt(&mut app, 3, TouchPhase::Ended, (b.0, b.1 + 400.0));
    doigt(&mut app, 1, TouchPhase::Ended, a);
    let mut choisies = app.store.selected_image_ids.to_vec();
    choisies.sort();
    assert_eq!(choisies, ["a", "b"], "le vide n'a rien vidé");
    assert_eq!(app.ui.context_menu_at, None, "aucun menu");
    assert_eq!(
        app.store.active_board().unwrap().images.len(),
        2,
        "rien d'annulé"
    );
}

/// 🐞 515 : devant le passé, les doigts ne changent rien au présent qu'on ne voit pas, et le geste le dit, comme au clavier.
#[test]
fn bug_515_devant_le_passe_les_doigts_ne_touchent_pas_au_present() {
    use crate::dock::temps::TempsIntent;
    use crate::interactions::temps::PASSE_INTOUCHABLE;
    let (mut app, ..) = crate::persist::disque::tests::trois_gestes("bug-515-doigts");
    app.agir_dans_le_temps(TempsIntent::Voir(1));
    let present = app.store.project.clone();
    let dit = |app: &mut GlucoseApp| {
        let dit = app.ui.current_toast.take().map(|t| t.message);
        assert_eq!(dit.as_deref(), Some(PASSE_INTOUCHABLE));
    };
    for n in [2, 3, 2] {
        app.ui.current_toast = None;
        // Le premier doigt choisit dans le passé, et le dit déjà : seul compte ce que disent les suivants.
        app.toucher.bref = Some(Bref {
            debut: Instant::now(),
            doigts: n,
            departs: Vec::new(),
        });
        app.plusieurs_tous_leves();
        dit(&mut app);
        assert!(app.store.project == present, "{n} doigts");
    }
    assert!(app.disque.voyage.is_some(), "on y est toujours");
    // L'appui long puis glisser : aucun rectangle, aucun choix dans le présent.
    let ici = (500.0, 500.0);
    doigt(&mut app, 0, TouchPhase::Started, ici);
    l_appui_prend(&mut app);
    app.ui.current_toast = None;
    doigt(&mut app, 0, TouchPhase::Moved, (900.0, 800.0));
    dit(&mut app);
    assert!(app.selection_box.is_none());
    doigt(&mut app, 0, TouchPhase::Ended, (900.0, 800.0));
    assert_eq!(app.store.compte_de_la_selection(), 0);
}

/// 🐞 626 — **deux doigts reprennent le dernier mot, où que se pose le premier** : tombé hors du texte, il validait la saisie, et
/// l'annulation emportait tout ce qu'on venait d'écrire.
#[test]
fn mot_626_deux_doigts_hors_du_texte_ne_reprennent_qu_un_mot() {
    use crate::interactions::text_edit::keys::Command;
    let (mut app, ..) = deux_images();
    app.ui.active_tool = crate::ui::ActiveTool::Text;
    assert!(app.place_with_tool(-300.0, 100.0));
    for mot in ["Le", " ", "pain", " ", "coûte", " ", "cher"] {
        app.apply_text_command(Command::Insert(mot.into()), false);
    }
    app.une_image_sans_fenetre((1_280, 720));
    let ecrit = |app: &GlucoseApp| app.editing_session.as_ref().map(|s| s.buffer.clone());
    assert_eq!(ecrit(&app).as_deref(), Some("Le pain coûte cher"));
    let (loin, a_cote) = ((900.0, 600.0), (980.0, 600.0));
    let deux = |app: &mut GlucoseApp, glisse: f64| {
        doigt(app, 1, TouchPhase::Started, loin);
        doigt(app, 2, TouchPhase::Started, a_cote);
        if glisse > 0.0 {
            doigt(app, 2, TouchPhase::Moved, (a_cote.0 + glisse, a_cote.1));
        }
        doigt(app, 2, TouchPhase::Ended, (a_cote.0 + glisse, a_cote.1));
        doigt(app, 1, TouchPhase::Ended, loin);
    };
    deux(&mut app, 0.0);
    let reste = ecrit(&app).expect("on écrit encore");
    assert_eq!(reste, "Le pain coûte ");
    // Pincer, pareil : la vue change, la saisie reste.
    deux(&mut app, 120.0);
    assert_eq!(ecrit(&app), Some(reste.clone()));
    // Un seul doigt, levé sur place, la valide comme avant.
    doigt(&mut app, 1, TouchPhase::Started, loin);
    assert!(app.editing_session.is_some(), "rien au poser");
    doigt(&mut app, 1, TouchPhase::Ended, loin);
    assert!(app.editing_session.is_none());
    let b = app.store.active_board().expect("un tableau");
    assert!(b
        .annotations
        .iter()
        .any(|a| a.own_text().as_ref() == Some(&reste)));
}
