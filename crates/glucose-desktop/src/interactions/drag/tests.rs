//! Le glisser joué sur le **vrai** `GlucoseApp`, par le chemin de la souris.
//!
//! Fiche 09 § 2.2 — « Au premier pixel bougé […] : ouverture d'une transaction ». Le noyau a
//! beau savoir tenir un geste continu, il ne vaut rien tant qu'aucun test ne prouve qu'un
//! appui, un déplacement et un relâchement l'atteignent — et surtout qu'un appui **sans**
//! déplacement ne l'atteint pas.

use super::*;
use crate::canvas::world_to_screen;
use crate::params::{Pointer, SceneOverlay};
use glucose_core::types::BoardImage;
use tiny_skia::Pixmap;
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

const SCREEN: (f32, f32) = (1440.0, 900.0);

/// Rend une frame : c'est ce qui remplit l'index spatial dont le test de clic dépend.
pub(super) fn render(app: &mut GlucoseApp) {
    let mut pixmap = Pixmap::new(SCREEN.0 as u32, SCREEN.1 as u32).expect("pixmap");
    let mut view = pixmap.as_mut();
    let overlay = SceneOverlay::sans_rien(&app.active_guides);
    app.renderer.render(
        &mut view,
        &app.store,
        &mut app.ui,
        overlay,
        Pointer { x: 0.0, y: 0.0 },
        crate::renderer::Regard::immobile(),
    );
}

/// Une application dont la caméra place l'origine du monde au milieu du canevas.
pub(super) fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.viewport.x = 400.0;
        b.viewport.y = 300.0;
    }
    app
}

pub(super) fn with_image(app: &mut GlucoseApp, id: &str, cx: f64, cy: f64) {
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_image(&board, BoardImage::new(id, cx, cy, 200.0, 100.0));
    render(app);
}

pub(super) fn image_x(app: &GlucoseApp, id: &str) -> f64 {
    app.store
        .active_board()
        .and_then(|b| b.images.iter().find(|i| i.id == id))
        .expect("image")
        .x
}

/// Appuie au centre de l'image `id`, là où elle est dessinée.
pub(super) fn press_on(app: &mut GlucoseApp, id: &str) {
    let vp = app.store.viewport();
    let img = app
        .store
        .active_board()
        .and_then(|b| b.images.iter().find(|i| i.id == id))
        .expect("image");
    let (sx, sy) = world_to_screen(img.x, img.y, &vp);
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
}

pub(super) fn drag_by(app: &mut GlucoseApp, dx: f64, steps: usize) {
    let vp = app.store.viewport();
    let (x0, y0) = app.mouse_pos;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        app.handle_cursor_moved(PhysicalPosition::new(x0 + dx * t * vp.scale, y0));
    }
}

pub(super) fn release(app: &mut GlucoseApp) {
    app.handle_mouse_up(MouseButton::Left);
}

/// § 2.2 — un glisser complet, si long soit-il, ne fait qu'**une** entrée d'annulation.
#[test]
fn test_live_1_a_drag_however_long_is_a_single_undo_entry() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0);
    let entries = app.store.undo_depth();

    press_on(&mut app, "I1");
    drag_by(&mut app, 120.0, 40); // quarante événements de souris
    release(&mut app);

    assert!(
        image_x(&app, "I1") > 100.0,
        "l'image a bien suivi : {}",
        image_x(&app, "I1")
    );
    assert_eq!(
        app.store.undo_depth(),
        entries + 1,
        "quarante pas, une seule entrée"
    );
    assert!(app.store.undo());
    assert_eq!(
        image_x(&app, "I1"),
        0.0,
        "un seul Ctrl+Z rend la position de départ"
    );
}

/// § 2.2 — **le test qui manquait.** Sélectionner n'est pas éditer : un appui suivi d'un
/// relâchement, sans le moindre pixel parcouru, ne laisse aucune trace — ni entrée
/// d'annulation, ni destruction de ce qui restait à rétablir.
///
/// C'est le comportement que la version de référence obtenait en n'ouvrant la transaction
/// qu'au premier pixel réellement parcouru, seuil de deux pixels compris. Ici l'ouverture
/// est à l'appui — elle ne coûte plus rien — et c'est l'écriture qui fait foi.
#[test]
fn test_live_2_clicking_a_card_without_moving_it_keeps_the_pending_redo() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0);
    with_image(&mut app, "I2", 400.0, 0.0);
    assert!(app.store.undo(), "on défait la création de I2");
    render(&mut app);
    assert_eq!(app.store.redo_depth(), 1);

    press_on(&mut app, "I1"); // un clic de sélection, pas un geste d'édition
    release(&mut app);

    assert_eq!(
        app.store.undo_depth(),
        1,
        "aucune entrée d'annulation créée"
    );
    assert_eq!(app.store.redo_depth(), 1, "et Ctrl+Y est toujours possible");
    assert!(app.store.redo());
    assert_eq!(app.store.active_board().unwrap().images.len(), 2);
}

/// Une application neuve n'a rien à défaire : la carte d'accueil est l'état de départ, pas
/// un geste de l'utilisateur. Sans cela, Ctrl+Z était actif dès le lancement.
/// **SNAP-2 — l'aimant du glisser, par la vraie souris** : une photo tirée à trois unités de
/// l'alignement avec sa voisine (sous le seuil de huit pixels à l'échelle 1) s'y pose
/// exactement, et le guide le dit. Les photos se posent par leur centre.
#[test]
fn test_snap_2_le_glisser_s_aimante_sur_une_voisine() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0);
    with_image(&mut app, "I2", 0.0, 400.0);
    let (x1, x2) = (image_x(&app, "I1"), image_x(&app, "I2"));
    assert_eq!(x1, x2, "alignées au départ");

    press_on(&mut app, "I1");
    drag_by(&mut app, 3.0, 3);
    // Bords et centre sont tous à trois unités : à égalité, le centre — la première ligne.
    assert_eq!(app.active_guides.x, Some(vec![x2]), "le guide des centres");
    release(&mut app);
    assert_eq!(image_x(&app, "I1"), x2, "aimantée : trois unités reprises");
}

/// **GLISSER-1 — un glisser à la souris s'écrit en une seule translation** : quarante
/// mouvements, un geste publié, une édition, qui va du départ à l'arrivée.
#[test]
fn test_glisser_1_un_glisser_a_la_souris_s_ecrit_en_une_translation() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0);
    app.store.journal.prendre_les_ecrits();

    press_on(&mut app, "I1");
    drag_by(&mut app, 120.0, 40);
    release(&mut app);

    let publies = app.store.journal.prendre_les_ecrits();
    assert_eq!(publies.len(), 1, "un geste");
    assert_eq!(
        publies[0].edits.len(),
        1,
        "une translation, et non quarante"
    );
    assert!(image_x(&app, "I1") > 100.0, "l'image a bien suivi");
}

/// **Un clic ne publie aucune version** : sélectionner n'est pas éditer, pour le document non
/// plus. La version dit à tout ce qui la suit — l'état « modifié », l'index, les panneaux, la
/// minimap, les itinéraires des flèches — que le document a changé ; un appui et un relâchement
/// sans le moindre pixel parcouru ne l'ont pas changé.
#[test]
fn test_live_5_un_clic_ne_publie_aucune_version() {
    let mut app = app();
    with_image(&mut app, "I1", 0.0, 0.0);
    let version = app.store.version;
    let modifie = app.is_dirty();

    press_on(&mut app, "I1");
    release(&mut app);

    assert_eq!(app.store.version, version, "aucune version publiée");
    assert_eq!(app.is_dirty(), modifie, "le document n'est pas « modifié »");
    press_on(&mut app, "I1");
    drag_by(&mut app, 50.0, 5);
    release(&mut app);
    assert_eq!(
        app.store.version,
        version + 1,
        "un vrai geste en publie une"
    );
}

#[test]
fn test_a_fresh_app_has_nothing_to_undo() {
    let app = GlucoseApp::new();
    assert!(!app.store.can_undo());
    assert!(!app.store.can_redo());
    assert_eq!(
        app.store.active_board().unwrap().annotations.len(),
        1,
        "la carte d'accueil est bien là"
    );
}

/// § 2.2 — « la rédaction d'un long mémo est annulée en un seul coup de Ctrl+Z ». Et elle
/// rend le **texte** d'avant, pas seulement la hauteur de la carte.
#[test]
fn test_live_3_undoing_a_text_edit_restores_the_previous_text() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        glucose_core::types::Annotation::Text {
            id: "T1".into(),
            x: 0.0,
            y: 0.0,
            width: Some(240.0),
            height: Some(48.0),
            text: "ancien".into(),
            font_size: Some(14.0),
            color: None,
            cursor_pos: None,
            source_file: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            libre: false,
        },
    );
    let entries = app.store.undo_depth();

    app.start_text_edit("T1".into(), "nouveau, sur\nplusieurs\nlignes".into());
    app.commit_editing();

    let text_of = |app: &GlucoseApp| match app
        .store
        .active_board()
        .unwrap()
        .annotations
        .iter()
        .find(|a| a.id() == "T1")
    {
        Some(glucose_core::types::Annotation::Text { text, .. }) => text.clone(),
        _ => panic!("T1 introuvable"),
    };
    assert_eq!(text_of(&app), "nouveau, sur\nplusieurs\nlignes");
    assert_eq!(
        app.store.undo_depth(),
        entries + 1,
        "une saisie = une entrée"
    );
    assert!(app.store.undo());
    assert_eq!(text_of(&app), "ancien", "Ctrl+Z rend le texte d'avant");
    assert!(app.store.redo());
    assert_eq!(
        text_of(&app),
        "nouveau, sur\nplusieurs\nlignes",
        "et Ctrl+Y le nouveau"
    );
}

/// Vider le texte d'une carte la supprime. Ce doit être un geste comme un autre : Ctrl+Z la
/// rend, et la pile qui précède reste intacte.
#[test]
fn test_live_4_emptying_a_text_card_deletes_it_undoably() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    with_image(&mut app, "I1", 0.0, 0.0);
    app.store.add_annotation(
        &board,
        glucose_core::types::Annotation::Text {
            id: "T1".into(),
            x: 300.0,
            y: 0.0,
            width: Some(240.0),
            height: Some(48.0),
            text: "à effacer".into(),
            font_size: Some(14.0),
            color: None,
            cursor_pos: None,
            source_file: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            libre: false,
        },
    );
    with_image(&mut app, "I2", 0.0, 300.0);
    let entries = app.store.undo_depth();
    let anns = app.store.active_board().unwrap().annotations.len();

    app.start_text_edit("T1".into(), "   ".into());
    app.commit_editing();

    assert_eq!(
        app.store.active_board().unwrap().annotations.len(),
        anns - 1,
        "la carte vide disparaît"
    );
    assert_eq!(app.store.undo_depth(), entries + 1);
    assert!(app.store.undo(), "Ctrl+Z la rend");
    assert_eq!(app.store.active_board().unwrap().annotations.len(), anns);
    assert!(
        app.store.undo(),
        "et le geste précédent (I2) est toujours là"
    );
    assert_eq!(app.store.active_board().unwrap().images.len(), 1);
    assert!(app.store.undo(), "et celui d'avant (T1)");
    assert!(app.store.undo(), "et I1");
    assert!(
        !app.store.can_undo(),
        "et c'est tout : rien n'a été perdu en route"
    );
}

// -- SEL-MULTI-1 : glisser toute une selection -------------------------------

/// Trois images posees cote a cote, toutes selectionnees.
fn app_avec_trois_images_selectionnees() -> GlucoseApp {
    let mut app = app();
    with_image(&mut app, "a", -300.0, 0.0);
    with_image(&mut app, "b", 0.0, 0.0);
    with_image(&mut app, "c", 300.0, 0.0);
    app.store.selected_image_ids = (vec!["a".into(), "b".into(), "c".into()]).into();
    app
}

/// **Glisser une image selectionnee deplace TOUTE la selection.**
///
/// Ses mots : « lorsque on selectionne plusieur image et on veux les moove bas ces juste pas
/// possible on peut que moove 1 image par 1 image ».
///
/// La cause tenait dans `select_image(id, false)`, qui commence par `clear_selection()` : la
/// pression ramenait la selection a UNE image avant meme que `init_item_drag` ne lise ce
/// qu'il devait deplacer. Les trois images etaient bien selectionnees a l'ecran, et une seule
/// suivait la souris.
#[test]
fn test_glisser_une_image_selectionnee_deplace_toute_la_selection() {
    let mut app = app_avec_trois_images_selectionnees();
    let avant = ["a", "b", "c"].map(|id| image_x(&app, id));

    // **Ce test echoue sur l'implementation d'avant**, et c'est la seule preuve qui compte :
    // en retirant la garde de `select_node`, cette assertion tombe avec le message qu'elle
    // porte -- la selection valait 1 au lieu de 3 des la pression.
    press_on(&mut app, "b");
    assert_eq!(
        app.store.selected_image_ids.len(),
        3,
        "la pression a reduit la selection avant meme que le glissement ne commence"
    );
    drag_by(&mut app, 120.0, 6);
    release(&mut app);

    let apres = ["a", "b", "c"].map(|id| image_x(&app, id));
    for (i, id) in ["a", "b", "c"].iter().enumerate() {
        let parcouru = apres[i] - avant[i];
        assert!(
            (parcouru - 120.0).abs() < 1.0,
            "{id} a parcouru {parcouru:.1} au lieu de 120 : la selection ne suit pas"
        );
    }
}

/// **Un clic simple sur un membre de la selection la ramene a lui seul.**
///
/// La reduction n'est pas supprimee, elle est differee : sans elle, on ne pourrait plus jamais
/// sortir d'une selection multiple sans passer par le vide. Ce test est la moitie qui empeche
/// de « corriger » le premier en gardant tout, tout le temps.
#[test]
fn test_un_clic_sans_deplacement_ramene_la_selection_a_l_element_presse() {
    let mut app = app_avec_trois_images_selectionnees();
    press_on(&mut app, "b");
    release(&mut app);
    assert_eq!(
        app.store.selected_image_ids,
        vec!["b".to_string()],
        "un clic simple doit ramener la selection a ce qu'il designe"
    );
}

/// **Presser sur une image HORS selection la remplace**, comme avant.
///
/// Rien de ce qui marchait ne doit changer : c'est la seule facon de savoir que la correction
/// n'a pas deplace le probleme.
#[test]
fn test_presser_hors_selection_remplace_la_selection() {
    let mut app = app();
    with_image(&mut app, "a", -300.0, 0.0);
    with_image(&mut app, "b", 0.0, 0.0);
    app.store.selected_image_ids = (vec!["a".into()]).into();

    press_on(&mut app, "b");
    assert_eq!(
        app.store.selected_image_ids,
        vec!["b".to_string()],
        "presser une image non selectionnee doit la choisir, elle seule"
    );
}

/// **Glisser ne reduit pas la selection au relachement.**
///
/// Le drapeau de reduction doit etre oublie des qu'un pixel a bouge, sinon le glissement
/// deplacerait tout puis ne garderait qu'une image selectionnee -- et le geste suivant
/// n'emporterait de nouveau qu'elle.
#[test]
fn test_apres_un_glissement_la_selection_reste_entiere() {
    let mut app = app_avec_trois_images_selectionnees();
    press_on(&mut app, "b");
    drag_by(&mut app, 120.0, 6);
    release(&mut app);
    assert_eq!(
        app.store.selected_image_ids.len(),
        3,
        "la selection a fondu apres le glissement"
    );
}

fn membre_de(app: &GlucoseApp, id: &str) -> Option<String> {
    app.store
        .image(&app.store.project.active_board_id, id)
        .and_then(|i| i.membrane_id.clone())
}

/// **MEMB-1, par les gestes de l'application** : lâcher une image dans une membrane la lui
/// donne, glisser la membrane l'emporte — même là où elle déborde, que la zone redessinée
/// couvre —, et chaque geste s'annule d'un seul `Ctrl+Z`.
#[test]
fn test_memb_1_une_membrane_garde_ce_qu_on_y_lache_et_l_emporte() {
    let mut app = app();
    app.ui.smart_align = false;
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        glucose_core::types::Annotation::membrane("M", 600.0, -200.0, 520.0, 400.0),
    );
    with_image(&mut app, "I1", 0.0, 0.0);
    assert_eq!(membre_de(&app, "I1"), None, "posée dehors");

    press_on(&mut app, "I1");
    drag_by(&mut app, 1100.0, 10);
    release(&mut app);
    // Une image se place par son centre : 1 100 est dans la membrane (jusqu'à 1 120), et son
    // bord droit, à 1 200, déborde.
    assert_eq!(image_x(&app, "I1"), 1100.0);
    assert_eq!(membre_de(&app, "I1").as_deref(), Some("M"), "lâchée dedans");

    app.store.clear_selection();
    app.store.select_annotation("M".into(), false);
    let vp = app.store.viewport();
    let (sx, sy) = world_to_screen(650.0, -150.0, &vp);
    app.init_item_drag(650.0, -150.0);
    app.handle_item_drag_move(sx + 100.0 * vp.scale, sy);
    app.finish_item_drag();
    assert_eq!(image_x(&app, "I1"), 1200.0, "la membrane l'emporte");

    assert!(app.store.undo());
    assert_eq!(image_x(&app, "I1"), 1100.0);
    assert_eq!(membre_de(&app, "I1").as_deref(), Some("M"));
    assert!(app.store.undo());
    assert_eq!(image_x(&app, "I1"), 0.0);
    assert_eq!(
        membre_de(&app, "I1"),
        None,
        "un Ctrl+Z rend la position ET la liberté"
    );
}

/// **GLISSER-2 — une main fractionnaire déplace de pixels entiers** (fiche 151) : sous Wayland,
/// la souris donne 10,37 pixels ; ce qu'on glisse garde la phase sous-pixel de son départ, donc
/// la texture qu'il avait — une membrane et tous ses textes ne se refont plus à chaque image.
#[test]
fn test_glisser_2_une_main_fractionnaire_avance_de_pixels_entiers() {
    let mut app = app();
    app.ui.smart_align = false;
    if let Some(b) = app.store.active_board_mut() {
        b.viewport.scale = 1.37;
        b.viewport.x = 400.55;
    }
    with_image(&mut app, "I1", 10.0, 0.0);
    app.store.clear_selection();
    app.store.select_image("I1".into(), false);
    let vp = app.store.viewport();
    let x0 = image_x(&app, "I1");
    let phase = |x: f64| world_to_screen(x, 0.0, &vp).0.rem_euclid(1.0);
    let (sx, sy) = world_to_screen(10.0, 0.0, &vp);
    app.init_item_drag(10.0, 0.0);
    for pas in [0.37, 10.37, 25.81, 40.5, 77.123] {
        app.handle_item_drag_move(sx + pas, sy + 0.61);
        let ecart = (image_x(&app, "I1") - x0) * vp.scale;
        assert!(
            (ecart - ecart.round()).abs() < 1e-9,
            "à {pas} pixels de la main, {ecart} pixels : pas un entier"
        );
        assert!(
            (phase(image_x(&app, "I1")) - phase(x0)).abs() < 1e-6,
            "la phase sous-pixel a changé à {pas}"
        );
    }
    assert!(
        ((image_x(&app, "I1") - x0) * vp.scale - 77.0).abs() < 1e-9,
        "la main au plus près, à un demi-pixel"
    );
    app.finish_item_drag();
}

/// **🐞 92, par la souris** (fiche 315) : une image lâchée contre le bord gauche d'une membrane
/// classique glisse jusqu'à la marge du cadre ; un seul `Ctrl+Z` rend la place et la liberté.
#[test]
fn test_cadre_1_lachee_contre_le_bord_elle_garde_la_marge() {
    let mut app = app();
    app.ui.smart_align = false;
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        glucose_core::types::Annotation::membrane("M", 600.0, -200.0, 520.0, 400.0),
    );
    with_image(&mut app, "I1", 0.0, 0.0);
    press_on(&mut app, "I1");
    // Son centre à 705 : son bord gauche, à 605, presque sur le trait de la membrane.
    drag_by(&mut app, 705.0, 10);
    release(&mut app);
    assert_eq!(membre_de(&app, "I1").as_deref(), Some("M"));
    assert_eq!(
        image_x(&app, "I1") - 100.0,
        600.0 + glucose_core::membrane_space::MARGE_DE_MEMBRANE,
        "la marge du cadre"
    );
    assert!(app.store.undo());
    assert_eq!(image_x(&app, "I1"), 0.0);
    assert_eq!(membre_de(&app, "I1"), None, "un Ctrl+Z rend tout");
}

/// **🐞 105 : `Maj`+clic sur un membre l'en retire** (sa note `text-ap8d-3352` ; comme Figma) —
/// tranché au relâchement : `Maj`+glisser déplace toujours toute la sélection, qui reste entière.
#[test]
fn test_105_maj_clic_retire_un_membre_et_maj_glisser_deplace_le_tout() {
    let mut app = app_avec_trois_images_selectionnees();
    app.modifiers = winit::keyboard::ModifiersState::SHIFT;
    press_on(&mut app, "b");
    release(&mut app);
    assert_eq!(app.store.selected_image_ids.to_vec(), ["a", "c"]);

    let mut app = app_avec_trois_images_selectionnees();
    app.modifiers = winit::keyboard::ModifiersState::SHIFT;
    let avant = image_x(&app, "a");
    press_on(&mut app, "b");
    drag_by(&mut app, 120.0, 6);
    release(&mut app);
    assert_eq!(
        app.store.selected_image_ids.len(),
        3,
        "glisser ne retire rien"
    );
    assert!(
        (image_x(&app, "a") - avant - 120.0).abs() < 1.0,
        "le tout a suivi"
    );
}
