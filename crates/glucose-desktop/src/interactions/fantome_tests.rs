//! **L'aimant propose, la main dispose**, joué par la vraie souris et par un vrai doigt : ce qu'on
//! tient suit la main au pixel près ; un fantôme montre la place alignée, et le lâcher l'accepte.

use super::drag::tests::{app, image_x, press_on, release, with_image};
use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::resize::Handle;
use glucose_core::smart_align::proposition::VOIR_MS;
use glucose_core::types::{Annotation, BoardImage, CanvasFolder};
use std::time::Duration;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, MouseButton, Touch, TouchPhase};
use winit::keyboard::ModifiersState;

/// Le temps passe sans que rien ne bouge : l'œil a vu ce qui se montre.
fn regarder(app: &mut GlucoseApp) {
    app.click_epoch -= Duration::from_secs_f64(2.0 * VOIR_MS / 1000.0);
}

/// La souris va d'un trait à `(dx, dy)` pixels d'où elle est.
fn bouger(app: &mut GlucoseApp, (dx, dy): (f64, f64)) {
    let (x, y) = app.mouse_pos;
    app.handle_cursor_moved(PhysicalPosition::new(x + dx, y + dy));
}

fn doigt(app: &mut GlucoseApp, phase: TouchPhase, (x, y): (f64, f64)) {
    app.toucher(&Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id: 1,
    });
}

/// Deux photos de 200 sur 100, alignées à gauche, l'une trois cents unités sous l'autre.
fn deux_photos() -> GlucoseApp {
    let mut app = app();
    app.ui.smart_align = true;
    with_image(&mut app, "tenue", 0.0, 0.0);
    with_image(&mut app, "voisine", 0.0, 300.0);
    app
}

fn fantome(app: &GlucoseApp) -> Option<Rect> {
    app.fantome_du_geste().map(|f| f.rect)
}

#[test]
fn ce_qu_on_tient_suit_la_main_et_le_lacher_accepte_le_fantome() {
    let mut app = deux_photos();
    let avant = app.store.undo_depth();
    press_on(&mut app, "tenue");
    for (pas, attendu) in [(3.0, 3.0), (2.0, 5.0), (-1.0, 4.0)] {
        bouger(&mut app, (pas, 0.0));
        assert_eq!(image_x(&app, "tenue"), attendu, "au pixel près");
        assert_eq!(fantome(&app), Some(Rect::new(-100.0, -50.0, 200.0, 100.0)));
        assert_eq!(app.active_guides.x, Some(vec![0.0]));
    }
    release(&mut app);
    assert_eq!(image_x(&app, "tenue"), 0.0, "sur la ligne");
    assert_eq!(fantome(&app), None);
    let ms = app.horloge_ms();
    let (reste, _) = app.renderer.glissements.decalage("tenue", ms);
    assert!((0.5..=4.0).contains(&reste), "elle y glisse : {reste}");
    assert_eq!(
        app.store.undo_depth(),
        avant,
        "revenue chez elle : rien à annuler"
    );
}

#[test]
fn un_seul_ctrl_z_defait_le_deplacement_et_l_alignement() {
    let mut app = deux_photos();
    app.store.add_image(
        &app.store.project.active_board_id.clone(),
        BoardImage::new("loin", 503.0, 0.0, 200.0, 100.0),
    );
    super::drag::tests::render(&mut app);
    press_on(&mut app, "loin");
    bouger(&mut app, (-500.0, 200.0));
    release(&mut app);
    assert_eq!(image_x(&app, "loin"), 0.0);
    assert!(app.store.undo());
    assert_eq!(image_x(&app, "loin"), 503.0);
}

#[test]
fn bouger_encore_apres_l_avoir_vu_pose_la_ou_est_la_main() {
    let mut app = deux_photos();
    press_on(&mut app, "tenue");
    bouger(&mut app, (3.0, 0.0));
    regarder(&mut app);
    bouger(&mut app, (3.0, 0.0));
    assert_eq!(fantome(&app), None, "refusé");
    assert_eq!(app.active_guides.x, None, "son guide aussi");
    release(&mut app);
    assert_eq!(image_x(&app, "tenue"), 6.0);
}

#[test]
fn un_clic_ne_deplace_rien_meme_pres_d_une_ligne() {
    let mut app = deux_photos();
    with_image(&mut app, "decalee", 4.0, 600.0);
    press_on(&mut app, "decalee");
    bouger(&mut app, (0.0, 0.0));
    assert_eq!(fantome(&app), None);
    release(&mut app);
    assert_eq!(image_x(&app, "decalee"), 4.0);
}

/// `Maj` tient un axe : l'aimant ne propose rien sur l'autre.
#[test]
fn maj_tenu_rien_ne_se_propose_sur_l_axe_quitte() {
    let mut app = deux_photos();
    with_image(&mut app, "decalee", 4.0, 600.0);
    press_on(&mut app, "decalee");
    app.modifiers = ModifiersState::SHIFT;
    bouger(&mut app, (0.0, 40.0));
    assert_eq!(app.active_guides.x, None);
    release(&mut app);
    assert_eq!(image_x(&app, "decalee"), 4.0);
}

/// Le doigt s'arrête à côté d'une ligne, puis glisse en se levant : le fantôme qu'il montrait vaut ; la
/// souris, elle, refuse au même instant.
#[test]
fn un_doigt_qui_glisse_en_se_levant_accepte_encore() {
    for au_doigt in [true, false] {
        let mut app = deux_photos();
        let (x, y) = app.store.viewport().vers_l_ecran((0.0, 0.0));
        if au_doigt {
            // Un doigt ne glisse que ce qui est choisi (🐞 611).
            app.store.select_image("tenue".into(), false);
            doigt(&mut app, TouchPhase::Started, (x, y));
            doigt(&mut app, TouchPhase::Moved, (x + 30.0, y));
            doigt(&mut app, TouchPhase::Moved, (x + 3.0, y));
        } else {
            press_on(&mut app, "tenue");
            bouger(&mut app, (30.0, 0.0));
            bouger(&mut app, (-27.0, 0.0));
        }
        assert!(fantome(&app).is_some());
        regarder(&mut app);
        if au_doigt {
            doigt(&mut app, TouchPhase::Moved, (x + 7.0, y));
            doigt(&mut app, TouchPhase::Ended, (x + 7.0, y));
        } else {
            bouger(&mut app, (4.0, 0.0));
            release(&mut app);
        }
        let attendu = if au_doigt { 0.0 } else { 7.0 };
        assert_eq!(image_x(&app, "tenue"), attendu, "au doigt : {au_doigt}");
        assert!(!app.toucher.se_leve);
    }
}

#[test]
fn une_membrane_s_aligne_avec_tout_son_contenu() {
    let mut app = app();
    app.ui.smart_align = true;
    let b = app.store.project.active_board_id.clone();
    for (id, x, y) in [("haut", 0.0, -250.0), ("bas", 0.0, 100.0)] {
        app.store
            .add_annotation(&b, Annotation::membrane(id, x, y, 300.0, 200.0));
    }
    with_image(&mut app, "dedans", 150.0, 220.0);
    app.store.selected_image_ids.clear();
    app.store.select_annotation("bas".into(), false);
    app.store.rattacher_la_selection(&b);
    app.store.select_image("dedans".into(), false);
    app.store.rattacher_la_selection(&b);
    app.store.select_annotation("bas".into(), false);
    super::drag::tests::render(&mut app);
    app.init_item_drag(0.0, 0.0);
    let (sx, sy) = app.store.viewport().vers_l_ecran((5.0, 0.0));
    app.handle_item_drag_move(sx, sy);
    assert_eq!(image_x(&app, "dedans"), 155.0, "le contenu suit la main");
    assert_eq!(fantome(&app), Some(Rect::new(0.0, 100.0, 300.0, 200.0)));
    assert_eq!(
        tenu(&app),
        (Rect::new(5.0, 100.0, 300.0, 200.0), 60.0),
        "ses coins sont ceux d'une membrane"
    );
    app.finish_item_drag();
    assert_eq!(image_x(&app, "dedans"), 150.0, "et l'alignement");
}

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    super::resize::tests::image_box(app, id)
}

/// La photo tenue par son bord droit, menée à quatre unités du bord gauche de sa voisine.
fn tirer_pres_d_une_ligne(poignee: Handle) -> GlucoseApp {
    let mut app = app();
    app.ui.smart_align = true;
    with_image(&mut app, "tenue", 0.0, 0.0);
    with_image(&mut app, "voisine", 450.0, 300.0);
    app.store.select_image("tenue".into(), false);
    super::drag::tests::render(&mut app);
    let depart = boite(&app, "tenue");
    super::resize::tests::press_handle(&mut app, depart, poignee);
    bouger(&mut app, (246.0, 0.0));
    app
}

#[test]
fn la_poignee_suit_la_main_et_le_lacher_prend_la_taille_du_fantome() {
    let mut app = tirer_pres_d_une_ligne(Handle::Right);
    assert_eq!(boite(&app, "tenue").right(), 346.0, "au pixel près");
    assert_eq!(fantome(&app).map(|r| r.right()), Some(350.0));
    assert_eq!(app.active_guides.x, Some(vec![350.0]));
    assert_eq!(tenu(&app), (boite(&app, "tenue"), 0.0));
    release(&mut app);
    assert_eq!(boite(&app, "tenue").right(), 350.0);
    assert!(app.store.undo());
    assert_eq!(boite(&app, "tenue").right(), 100.0, "un seul Ctrl+Z");
}

#[test]
fn une_taille_se_refuse_comme_une_place() {
    let mut app = tirer_pres_d_une_ligne(Handle::Right);
    regarder(&mut app);
    bouger(&mut app, (-3.0, 0.0));
    assert_eq!(fantome(&app), None);
    release(&mut app);
    assert_eq!(boite(&app, "tenue").right(), 343.0);
}

/// Un coin garde les proportions : il ne suit qu'une ligne, et sa hauteur se déduit.
#[test]
fn un_coin_s_aligne_en_gardant_ses_proportions() {
    let mut app = tirer_pres_d_une_ligne(Handle::BottomRight);
    let tenue = boite(&app, "tenue");
    let il_manque = 350.0 - tenue.right();
    bouger(&mut app, (il_manque - 3.0, (il_manque - 3.0) / 2.0));
    let vu = fantome(&app).expect("un fantôme");
    assert!((vu.right() - 350.0).abs() < 1e-6, "{vu:?}");
    assert!((vu.width / vu.height - 2.0).abs() < 1e-9, "{vu:?}");
    release(&mut app);
    assert_eq!(boite(&app, "tenue"), vu, "le lâcher donne ce qu'on a vu");
}

/// Une poignée touchée sans bouger, ou un geste abandonné, ne prend aucune taille.
#[test]
fn echap_rend_la_taille_de_depart() {
    let mut app = tirer_pres_d_une_ligne(Handle::Right);
    assert!(app.cancel_resize());
    assert_eq!(fantome(&app), None);
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(boite(&app, "tenue").right(), 100.0);
}

/// Refuser une ligne n'efface que son guide : l'autre axe garde la sienne.
#[test]
fn refuser_un_axe_laisse_l_autre() {
    let mut app = deux_photos();
    with_image(&mut app, "a_cote", 500.0, 2.0);
    press_on(&mut app, "tenue");
    bouger(&mut app, (3.0, 0.0));
    let guides = |app: &GlucoseApp| (app.active_guides.x.is_some(), app.active_guides.y.is_some());
    assert_eq!(guides(&app), (true, true));
    regarder(&mut app);
    bouger(&mut app, (3.0, 0.0));
    assert_eq!(guides(&app), (false, true));
    release(&mut app);
    assert_eq!(boite(&app, "tenue"), Rect::new(-94.0, -48.0, 200.0, 100.0));
}

/// Au-dessus d'un dossier, le lâcher range : l'aimant n'y propose pas une place à côté.
#[test]
fn rien_ne_se_propose_au_dessus_d_un_dossier() {
    let propose = |dossier: bool| {
        let mut app = deux_photos();
        with_image(&mut app, "dessous", 403.0, 300.0);
        if dossier {
            let board = app.store.project.active_board_id.clone();
            let mut d = CanvasFolder::new("d", "archive", "");
            (d.x, d.y) = (300.0, -75.0);
            app.store.create_folder(&board, d);
        }
        press_on(&mut app, "tenue");
        bouger(&mut app, (400.0, 0.0));
        assert_eq!(app.glisser.depot.is_some(), dossier);
        fantome(&app).is_some()
    };
    assert!(propose(false), "la scène distingue");
    assert!(!propose(true));
}

/// Un refus ne vaut que pour son geste : reprise, la photo retrouve sa ligne.
#[test]
fn un_geste_neuf_oublie_le_refus() {
    let mut app = deux_photos();
    press_on(&mut app, "tenue");
    bouger(&mut app, (3.0, 0.0));
    regarder(&mut app);
    bouger(&mut app, (3.0, 0.0));
    release(&mut app);
    assert_eq!(image_x(&app, "tenue"), 6.0, "refusé");
    press_on(&mut app, "tenue");
    bouger(&mut app, (-3.0, 0.0));
    release(&mut app);
    assert_eq!(image_x(&app, "tenue"), 0.0);
}

/// Passé d'une membrane à une autre, le geste repart de la main : le refus d'avant, compté depuis
/// l'ancien départ, y viserait une autre place.
#[test]
fn changer_de_membrane_en_chemin_oublie_le_refus() {
    let mut app = deux_photos();
    press_on(&mut app, "tenue");
    bouger(&mut app, (3.0, 0.0));
    regarder(&mut app);
    bouger(&mut app, (3.0, 0.0));
    assert_eq!(fantome(&app), None, "refusé");
    let main = app.store.viewport().vers_le_monde(app.mouse_pos);
    app.reprendre_le_glisser(main);
    bouger(&mut app, (-3.0, 0.0));
    assert!(fantome(&app).is_some());
}

/// Une photo penchée n'a pas de bord droit à poser sur une ligne : l'aimant se tait.
#[test]
fn une_photo_penchee_ne_se_propose_aucune_taille() {
    let propose = |angle: f64| {
        let mut app = app();
        app.ui.smart_align = true;
        with_image(&mut app, "tenue", 0.0, 0.0);
        with_image(&mut app, "ligne", 250.0, 300.0);
        let board = app.store.project.active_board_id.clone();
        (app.store).update_image(&board, "tenue", |i| i.rotation = angle);
        app.store.select_image("tenue".into(), false);
        super::drag::tests::render(&mut app);
        let depart = boite(&app, "tenue");
        super::resize::tests::press_handle(&mut app, depart, Handle::Right);
        bouger(&mut app, (46.0, 0.0));
        assert!(app.resize_session.as_ref().is_some_and(|s| s.moved));
        fantome(&app).is_some()
    };
    assert!(propose(0.0), "la scène distingue");
    assert!(!propose(0.03));
}

/// Ce que la main tient pendant que l'aimant propose, et le rayon de ses coins.
fn tenu(app: &GlucoseApp) -> (Rect, f32) {
    let tenu = app.fantome_du_geste().and_then(|f| f.tenu);
    let tenu = tenu.expect("ce que la main tient");
    (tenu.boite, tenu.rayon)
}

#[test]
fn le_fantome_sait_ce_que_la_main_tient_et_ou() {
    let mut app = deux_photos();
    press_on(&mut app, "tenue");
    for (pas, la) in [(3.0, 3.0), (2.0, 5.0)] {
        bouger(&mut app, (pas, 0.0));
        assert_eq!(
            tenu(&app),
            (Rect::new(la - 100.0, -50.0, 200.0, 100.0), 0.0)
        );
    }
    release(&mut app);
}

/// Plusieurs nœuds se tiennent par leur cadre : ses coins sont droits, même quand l'un d'eux est rond.
#[test]
fn une_selection_se_tient_par_son_cadre() {
    let mut app = deux_photos();
    let b = app.store.project.active_board_id.clone();
    let ronde = Annotation::membrane("ronde", -100.0, -400.0, 300.0, 200.0);
    app.store.add_annotation(&b, ronde);
    app.store.select_annotation("ronde".into(), false);
    app.store.select_image("tenue".into(), true);
    super::drag::tests::render(&mut app);
    app.init_item_drag(0.0, 0.0);
    let (sx, sy) = app.store.viewport().vers_l_ecran((3.0, 0.0));
    app.handle_item_drag_move(sx, sy);
    assert_eq!(tenu(&app), (Rect::new(-97.0, -400.0, 300.0, 450.0), 0.0));
}
