//! Le « + » par la vraie souris : montré, pris, lâché (fiche 666).

use super::*;
use glucose_core::plus::Cote;
use winit::event::MouseButton;

/// Un texte choisi, seul au milieu d'un tableau vide, et une image peinte.
fn application() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
        (b.viewport.x, b.viewport.y, b.viewport.scale) = (400.0, 300.0, 1.0);
    }
    let board = app.store.project.active_board_id.clone();
    let mut note = Annotation::text("note", 0.0, 0.0, "une idée");
    if let Annotation::Text { width, height, .. } = &mut note {
        (*width, *height) = (Some(200.0), Some(80.0));
    }
    app.store.add_annotation(&board, note);
    app.store.set_selected_annotation_ids(vec!["note".into()]);
    app.store.journal.clear();
    app.une_image_sans_fenetre((1200, 800));
    app
}

fn a_l_ecran(app: &GlucoseApp, p: (f64, f64)) -> (f64, f64) {
    app.store.viewport().vers_l_ecran(p)
}

/// Prend le « + » de ce côté et le mène à ce point du monde, s'il y en a un.
fn tirer(app: &mut GlucoseApp, cote: Cote, jusqu_a: Option<(f64, f64)>) {
    let plus = *app
        .ui
        .plus
        .iter()
        .find(|p| p.cote == cote)
        .expect("son « + »");
    let ici = a_l_ecran(app, plus.centre);
    app.handle_cursor_moved(ici.into());
    app.handle_mouse_down(MouseButton::Left, 1200.0, 800.0);
    if let Some(p) = jusqu_a {
        let la = a_l_ecran(app, p);
        app.handle_cursor_moved(la.into());
    }
}

fn lacher(app: &mut GlucoseApp) {
    app.handle_mouse_up(MouseButton::Left);
}

fn notes(app: &GlucoseApp) -> &[Annotation] {
    &app.store.active_board().expect("le tableau").annotations
}

/// Le nœud où va la flèche partie de la note.
fn au_bout(app: &GlucoseApp) -> Option<String> {
    notes(app).iter().find_map(|a| match a {
        Annotation::Arrow {
            source_id: Some(s),
            target_id,
            ..
        } if s == "note" => target_id.clone(),
        _ => None,
    })
}

#[test]
fn plus_666_un_noeud_choisi_en_montre_quatre_et_un_geste_les_cache() {
    let mut app = application();
    assert_eq!(app.ui.plus.len(), 4);
    app.store.clear_selection();
    app.une_image_sans_fenetre((1200, 800));
    assert!(app.ui.plus.is_empty(), "rien de choisi");
    app.store.set_selected_annotation_ids(vec!["note".into()]);
    app.ui.active_tool = ActiveTool::Text;
    app.une_image_sans_fenetre((1200, 800));
    assert!(app.ui.plus.is_empty(), "un outil en main");
}

/// Dans le vide : un texte ouvert, relié, là où la main l'a lâché — et un seul `Ctrl+Z`.
#[test]
fn plus_666_lache_dans_le_vide_une_idee_reliee_nait() {
    let mut app = application();
    tirer(&mut app, Cote::Droite, Some((500.0, 200.0)));
    lacher(&mut app);
    let neuf = app
        .editing_session
        .as_ref()
        .expect("on écrit")
        .ann_id
        .clone();
    assert_eq!(au_bout(&app), Some(neuf.clone()));
    let r = (notes(&app).iter())
        .find(|a| a.id() == neuf)
        .and_then(Annotation::rect);
    let r = r.expect("sa boîte");
    assert!(
        (r.left - 500.0).abs() < 1.0 && (r.center().y - 200.0).abs() < 1.0,
        "{r:?}"
    );
    assert_eq!(notes(&app).len(), 3, "la note, le texte, une seule flèche");
    app.editing_session.as_mut().expect("ouverte").buffer = "la suite".into();
    app.commit_editing();
    app.store.undo();
    if notes(&app).len() > 1 {
        app.store.undo(); // les mots, puis la naissance : comme « Répondre » (201)
    }
    assert_eq!(
        notes(&app).len(),
        1,
        "le texte et sa flèche partent ensemble"
    );
}

#[test]
fn plus_666_lache_sur_un_noeud_il_relie() {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::sticky("autre", 500.0, 0.0, "là"));
    app.store.set_selected_annotation_ids(vec!["note".into()]);
    app.une_image_sans_fenetre((1200, 800));
    tirer(&mut app, Cote::Droite, Some((560.0, 40.0)));
    lacher(&mut app);
    assert_eq!(au_bout(&app).as_deref(), Some("autre"));
    assert!(app.editing_session.is_none(), "rien ne naît");
    assert_eq!(notes(&app).len(), 3);
}

/// **Relier un texte à deux autres : deux « + », sans le retoucher** (fiche 708). Joué à la main, le troisième geste ne trouvait plus
/// rien à tirer : la flèche neuve était choisie. L'outil Flèche, lui, laisse la sienne choisie.
#[test]
fn neuve_708_un_plus_tire_rend_sa_source() {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    for (id, x, y) in [("a droite", 500.0, 0.0), ("dessous", 0.0, 300.0)] {
        app.store
            .add_annotation(&board, Annotation::sticky(id, x, y, "là"));
    }
    app.store.set_selected_annotation_ids(vec!["note".into()]);
    app.une_image_sans_fenetre((1200, 800));
    for (cote, la) in [(Cote::Droite, (560.0, 40.0)), (Cote::Dessous, (60.0, 340.0))] {
        tirer(&mut app, cote, Some(la));
        lacher(&mut app);
        assert_eq!(app.store.selected_annotation_ids, ["note"], "{cote:?}");
        app.une_image_sans_fenetre((1200, 800));
    }
    let bouts = notes(&app).iter().filter_map(|a| match a {
        Annotation::Arrow {
            source_id,
            target_id,
            ..
        } => Some((source_id.as_deref()?, target_id.as_deref()?)),
        _ => None,
    });
    assert_eq!(
        bouts.collect::<Vec<_>>(),
        [("note", "a droite"), ("note", "dessous")]
    );
}

/// Un simple clic pose le texte du côté choisi, sans recouvrir la note.
#[test]
fn plus_666_un_clic_pose_juste_a_cote() {
    let mut app = application();
    tirer(&mut app, Cote::Dessous, None);
    lacher(&mut app);
    let neuf = au_bout(&app).expect("relié");
    let r = (notes(&app).iter())
        .find(|a| a.id() == neuf)
        .and_then(Annotation::rect);
    assert!(r.expect("sa boîte").top > 80.0, "dessous : {r:?}");
}

/// **Un clic du côté d'un voisin** (fiche 676) : la suite se pose plus loin de ce côté-là, à la main de « Répondre » ; jamais sur
/// lui, même assez grand pour la porter, ni de l'autre côté du nœud.
#[test]
fn plus_676_un_clic_saute_le_voisin_sans_changer_de_cote() {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    let photo = glucose_core::types::BoardImage::new("p", 100.0, 630.0, 1200.0, 1000.0);
    let haut = photo.rect();
    app.store.add_image(&board, photo);
    app.store.clear_selection();
    app.store.set_selected_annotation_ids(vec!["note".into()]);
    app.une_image_sans_fenetre((1200, 800));
    tirer(&mut app, Cote::Dessous, None);
    lacher(&mut app);
    let neuf = au_bout(&app).expect("relié, de la note à lui");
    let r = (notes(&app).iter())
        .find(|a| a.id() == neuf)
        .and_then(Annotation::rect)
        .expect("sa boîte");
    assert!(r.top >= haut.bottom(), "au-delà de la photo : {r:?}");
}

/// `Échap` avant de lâcher : le document et le choix sont ceux d'avant.
#[test]
fn plus_666_echap_rend_tout() {
    let mut app = application();
    let avant = app.store.project.clone();
    tirer(&mut app, Cote::Droite, Some((500.0, 200.0)));
    app.escape_gesture();
    lacher(&mut app);
    assert_eq!(app.store.project.boards, avant.boards);
    assert_eq!(app.store.selected_annotation_ids.to_vec(), ["note"]);
    assert_eq!(app.store.undo_depth(), 0);
}

/// **Un second doigt posé sur un « + » tenu ne fait rien naître** : pincer n'est pas demander un texte.
#[test]
fn plus_666_deux_doigts_ne_font_rien_naitre() {
    use winit::event::{DeviceId, Touch, TouchPhase};
    let mut app = application();
    let plus = *app
        .ui
        .plus
        .iter()
        .find(|p| p.cote == Cote::Droite)
        .expect("son « + »");
    let (x, y) = a_l_ecran(&app, plus.centre);
    for (id, ou) in [(1, (x, y)), (2, (x + 120.0, y + 60.0))] {
        app.toucher(&Touch {
            device_id: DeviceId::dummy(),
            phase: TouchPhase::Started,
            location: ou.into(),
            force: None,
            id,
        });
    }
    assert_eq!(notes(&app).len(), 1, "ni texte, ni flèche");
    assert!(app.editing_session.is_none() && app.draw_session.is_none());
}

/// **Il ne se montre pas là où une poignée se prendrait** : une photo tournée de 45 degrés a ses coins au milieu des côtés de
/// sa boîte, et la bande qui la tourne juste après eux.
#[test]
fn plus_666_un_coin_passe_avant_lui() {
    let mut app = application();
    let board = app.store.project.active_board_id.clone();
    let mut photo = glucose_core::types::BoardImage::new("p", 100.0, 60.0, 200.0, 200.0);
    photo.rotation = std::f64::consts::FRAC_PI_4;
    app.store.remove_annotations(&board, &["note"]);
    app.store.add_image(&board, photo);
    app.store.set_selected_image_ids(vec!["p".into()]);
    app.une_image_sans_fenetre((1200, 800));
    assert!(app.ui.plus.is_empty(), "{:?}", app.ui.plus);
}

/// **Coupé par le bord de la fenêtre, il ne se montre pas** (fiche 708) ; les autres côtés gardent le leur.
#[test]
fn plus_708_coupe_par_le_bord_il_ne_se_montre_pas() {
    let mut app = application();
    let gauche = |app: &GlucoseApp| app.ui.plus.iter().any(|p| p.cote == Cote::Gauche);
    let demi = f64::from(crate::renderer::plus::COTE) / 2.0;
    for (ecart, montre) in [(demi + 2.0, true), (demi - 2.0, false)] {
        let centre = (app.ui.plus.iter())
            .find(|p| p.cote == Cote::Gauche)
            .expect("il se montrait")
            .centre;
        let x = a_l_ecran(&app, centre).0;
        let board = app.store.active_board_mut().expect("un tableau");
        board.viewport.x += ecart - x;
        app.une_image_sans_fenetre((1200, 800));
        assert_eq!(gauche(&app), montre, "à {ecart} du bord");
    }
    assert_eq!(app.ui.plus.len(), 3, "les trois autres restent");
}

/// **La barre et les « + » savent quelle main les prend** (fiche 676) : un doigt, même levé, jusqu'à ce qu'une souris revienne.
#[test]
fn plus_676_la_main_est_un_doigt_jusqu_a_la_souris() {
    use winit::event::{DeviceId, Touch, TouchPhase};
    let mut app = application();
    assert!(!app.ui.au_doigt, "la souris d'abord");
    for phase in [TouchPhase::Started, TouchPhase::Ended] {
        app.toucher(&Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: (900.0, 700.0).into(),
            force: None,
            id: 1,
        });
        app.une_image_sans_fenetre((1200, 800));
        assert!(app.ui.au_doigt, "{phase:?}");
    }
    app.handle_cursor_moved((500.0, 500.0).into());
    app.une_image_sans_fenetre((1200, 800));
    assert!(!app.ui.au_doigt, "la souris est revenue");
}
