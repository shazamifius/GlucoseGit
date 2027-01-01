//! Les boutons de la barre d'outils, joués sur le **vrai** `GlucoseApp`, par le chemin de la
//! souris.
//!
//! Un bouton dont la fonction n'existe pas encore a deux façons honnêtes d'exister : ne pas
//! être là, ou dire qu'il ne fait rien. Il n'en a aucune d'annoncer ce qu'il n'a pas fait.
//! Ces tests tiennent la seconde pour les fonctions que la fiche 09 attend encore — export
//! (§ 5), storyboard (§ 8), collaboration (§ 9) — et tomberont le jour où l'une arrive, ce
//! qui est le but : ils sont la liste de ce qui manque, exécutable.

use super::*;
use crate::dock::{compute_panel_layouts, plugins, storyboard, TabId};
use crate::interactions::tools::NEW_CONTAINER_SIZE;
use crate::params::ScaledRect;
use crate::ui::{layout_topbar, ActiveTool, UiAction};
use winit::event::MouseButton;

const SCREEN: (f32, f32) = (1440.0, 900.0);

/// Clique au centre du bouton de la barre d'outils qui porte `action`.
fn click_topbar(app: &mut GlucoseApp, action: UiAction) {
    let img_count = app
        .store
        .active_board()
        .map(|b| b.images.len())
        .unwrap_or(0);
    let layout = layout_topbar(SCREEN.0, &app.ui, &app.renderer.typography, img_count);
    let btn = layout
        .buttons
        .iter()
        .find(|b| b.action == action)
        .unwrap_or_else(|| panic!("aucun bouton pour {action:?}"));
    let (cx, cy) = ((btn.x + btn.w / 2.0) as f64, (btn.y + btn.h / 2.0) as f64);
    app.handle_cursor_moved(PhysicalPosition::new(cx, cy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);
}

/// **Collaborer ouvre la collaboration** (fiches 116 et 117) — par la souris, sur le vrai bouton :
/// partager ce canevas, le rejoindre, et la porte aux IA publiques, qui s'ouvre de là. Avant la
/// fiche 116, il disait « pas encore disponible » : le message qui simulait est parti.
#[test]
fn test_the_collab_button_opens_collaboration_and_the_public_door() {
    use crate::ui::question::Suite;
    let mut app = GlucoseApp::new();
    click_topbar(&mut app, UiAction::ToggleCollab);
    let Some((question, Suite::Collaborer)) = app.ui.question.take() else {
        panic!("la question de Collaborer");
    };
    assert_eq!(question.titre, "Collaborer");
    let reponse = |app: &GlucoseApp, debut: &str| {
        let question = app.ui.question.as_ref().map(|(q, _)| q);
        let mut choix = question.into_iter().flat_map(|q| q.choix.iter());
        choix
            .find(|(l, _)| l.starts_with(debut))
            .map(|(_, r)| *r)
            .unwrap_or_else(|| panic!("« {debut} » parmi les choix"))
    };
    app.ui.question = Some((question, Suite::Collaborer));
    // Une seule fenêtre (fiche 192) : on y partage et rejoint ; les IA ont leur étage.
    reponse(&app, "Partager ce document");
    reponse(&app, "Rejoindre");
    app.repondre_a_collaborer(reponse(&app, "IA…"));
    app.repondre_a_collaborer(reponse(&app, "L'accès d'une IA"));
    let Some((porte, Suite::PortePublique)) = &app.ui.question else {
        panic!("la question de la porte");
    };
    assert_eq!(porte.titre, "L'accès d'une IA");
    assert!(porte.texte.starts_with("Fermé."));
}

/// Trans-domaines n'a pas encore de fonction — de la recherche, à une demande du 15/10 : le clic
/// ne l'allume pas, et **il dit qu'il viendra** (fiche 71 ; avant, il se
/// taisait, fiche 29 § 3.1 — le seul bouton qui ne disait pas qu'il ne faisait rien). Le test
/// passe par la souris, pas par l'état : c'est l'état posé à la main qui a caché, une session
/// entière, que le bouton ne basculait pas.
#[test]
fn test_the_trans_domain_button_says_it_is_coming() {
    let mut app = GlucoseApp::new();
    for _ in 0..2 {
        app.ui.current_toast = None;
        click_topbar(&mut app, UiAction::TransDomain);
        assert_eq!(
            app.ui.toast_message(),
            Some(crate::ui::NOT_YET_TRANS_DOMAINES),
            "il dit qu'il viendra"
        );
        let barre = layout_topbar(SCREEN.0, &app.ui, &app.renderer.typography, 0);
        let bouton = barre
            .buttons
            .iter()
            .find(|b| b.action == UiAction::TransDomain)
            .expect("le bouton reste posé");
        assert!(!bouton.active, "il ne s'allume jamais");
    }
}

/// **STORYBOARD-1, par la vraie souris** : « Activer » ferme le panneau et arme la grille ; un
/// clic sur le canevas pose deux rangées de cases, centrées sous lui ; un seul `Ctrl+Z` les
/// retire. Avant, le bouton disait « pas encore disponible » et rien ne naissait.
#[test]
fn test_storyboard_1_activer_puis_poser_la_grille() {
    let mut app = GlucoseApp::new();
    app.store.clear_selection();
    click_topbar(&mut app, UiAction::ToggleStoryboard);
    assert!(
        app.dock_manager.is_open(TabId::Storyboard),
        "le panneau s'ouvre"
    );
    let s = crate::theme::clamp_ui_scale(app.ui.scale());
    let frame = compute_panel_layouts(
        &app.dock_manager,
        &app.store,
        SCREEN.0,
        SCREEN.1,
        app.ui.header_height(),
        s,
    )
    .into_iter()
    .find(|b| b.tab == TabId::Storyboard)
    .expect("le panneau ouvert a un cadre");
    let contenu = storyboard::Contenu::du(&app.store, &app.ui.storyboard);
    let layout = storyboard::layout_storyboard_panel(
        cadre_de(&frame, s),
        &app.dock_manager.storyboard,
        &contenu,
    );
    let (cx, cy) = (
        (layout.activate_button.x + layout.activate_button.w / 2.0) as f64,
        (layout.activate_button.y + layout.activate_button.h / 2.0) as f64,
    );
    app.handle_cursor_moved(PhysicalPosition::new(cx, cy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);
    assert!(
        !app.dock_manager.is_open(TabId::Storyboard),
        "le panneau se ferme pour laisser voir le canevas"
    );
    assert!(
        app.ui.placement.storyboard.is_some(),
        "la grille suit le curseur"
    );
    assert!(
        !app.fantome_du_storyboard().is_empty(),
        "et son fantôme se voit"
    );
    app.la_main_est_partie();
    assert!(
        app.fantome_du_storyboard().is_empty(),
        "un doigt levé n'est plus nulle part (446)"
    );

    // FANTOME-1 (fiche 66) : au survol, le coin haut gauche du fantôme est sous le curseur —
    // comme un tracé qui partirait de là ; et le clic pose la première case exactement là.
    let (px, py) = (900.0, 500.0);
    app.handle_cursor_moved(PhysicalPosition::new(px, py));
    let vp = app.store.viewport();
    let (wx, wy) = vp.vers_le_monde((px, py));
    let fantome = app.fantome_du_storyboard();
    assert_eq!(
        (fantome[0].left, fantome[0].top),
        (wx, wy),
        "au survol, le fantôme part du curseur"
    );
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);
    let board = app.store.project.active_board_id.clone();
    let cases: Vec<_> = crate::epreuve::les_cases(&app.store, &board)
        .into_iter()
        .cloned()
        .collect();
    assert_eq!(cases.len(), 8, "deux rangées de quatre");
    assert_eq!(
        (cases[0].x, cases[0].y),
        (wx, wy),
        "le clic pose là où le fantôme était"
    );
    assert!(
        app.ui.placement.storyboard.is_none(),
        "posée, elle ne suit plus"
    );
    app.annuler();
    assert!(
        crate::epreuve::les_cases(&app.store, &board).is_empty(),
        "un seul Ctrl+Z la retire"
    );
}

#[test]
fn plugins_236_le_bouton_installer_demande_l_adresse() {
    let mut app = GlucoseApp::new();
    click_topbar(&mut app, UiAction::TogglePlugins);
    assert!(
        app.dock_manager.is_open(TabId::Plugins),
        "le panneau s'ouvre"
    );

    let s = crate::theme::clamp_ui_scale(app.ui.scale());
    let frame = compute_panel_layouts(
        &app.dock_manager,
        &app.store,
        SCREEN.0,
        SCREEN.1,
        app.ui.header_height(),
        s,
    )
    .into_iter()
    .find(|b| b.tab == TabId::Plugins)
    .expect("le panneau ouvert a un cadre");
    let layout = plugins::layout_plugins_panel(cadre_de(&frame, s));
    let (cx, cy) = (
        (layout.install_button.x + layout.install_button.w / 2.0) as f64,
        (layout.install_button.y + layout.install_button.h / 2.0) as f64,
    );
    app.handle_cursor_moved(PhysicalPosition::new(cx, cy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);

    let question = app.ui.question.as_ref().expect("il demande l'adresse");
    assert_eq!(question.0.titre, "Installer un plugin");
}

// ── Fiche 07 — la gestuelle, chiffre par chiffre, sur le vrai GlucoseApp ────────────
use glucose_core::hit_priority::pick_consts;
use glucose_core::types::BoardImage;

fn render(app: &mut GlucoseApp) {
    let mut pixmap = tiny_skia::Pixmap::new(SCREEN.0 as u32, SCREEN.1 as u32).expect("pixmap");
    let mut view = pixmap.as_mut();
    let overlay = crate::params::SceneOverlay::sans_rien(&app.active_guides);
    app.renderer.render(
        &mut view,
        &app.store,
        &mut app.ui,
        overlay,
        crate::params::Pointer { x: 0.0, y: 0.0 },
        crate::renderer::Regard::immobile(),
    );
}

fn canvas_app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.viewport.x = 400.0;
        b.viewport.y = 300.0;
    }
    app
}

fn screen_of(app: &GlucoseApp, wx: f64, wy: f64) -> (f64, f64) {
    let vp = app.store.viewport();
    vp.vers_l_ecran((wx, wy))
}

fn click_at(app: &mut GlucoseApp, sx: f64, sy: f64) {
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);
}

/// § 1 — « DOUBLE_CLICK_WINDOW » : deux clics sur une carte de texte à moins de 350 ms
/// ouvrent l'édition ; à plus de 350 ms, non. Une seule fenêtre, celle du noyau.
#[test]
fn test_a_double_click_opens_the_editor_inside_350_ms_and_not_beyond() {
    let mut app = canvas_app();
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        glucose_core::types::Annotation::Text {
            id: "T1".into(),
            x: 0.0,
            y: 0.0,
            width: Some(240.0),
            height: Some(48.0),
            text: "bonjour".into(),
            font_size: Some(14.0),
            color: None,
            cursor_pos: None,
            source_file: None,
            membrane_id: None,
            domains: Vec::new(),
            mirror_of: None,
            temporal_anchor: None,
            reserve: Default::default(),
            libre: false,
        },
    );
    render(&mut app);
    // (x, y) d'une annotation est son coin haut-gauche : le centre d'une carte de 240 × 48
    // posée à l'origine est en (120, 24). Sur le coin, une poignée gagnerait — à bon droit.
    let (sx, sy) = screen_of(&app, 120.0, 24.0);

    // Des ecarts LARGES : les bornes exactes se verifient sur `rang_du_clic`, qui ne lit pas
    // l'horloge. Viser une milliseconde de marge ici faisait echouer le test selon la charge
    // de la machine, sans rien dire de faux sur le code.
    for (elapsed_ms, opens) in [
        (pick_consts::DBLCLICK_MS as u64 / 2, true),
        (pick_consts::DBLCLICK_MS as u64 * 2, false),
    ] {
        app.editing_session = None;
        app.last_click = None;
        click_at(&mut app, sx, sy);
        // Le premier clic est daté de façon à s'être produit **exactement** `elapsed_ms`
        // avant maintenant.
        //
        // Reculer l'origine du temps, comme ce test le faisait, laissait le temps réel
        // s'ajouter à l'écart voulu : tout ce qui se passait entre les deux clics — un rendu,
        // une machine chargée, un autre banc en parallèle — allongeait la distance mesurée.
        // À 349 ms visés pour une limite à 350, deux millisecondes de retard suffisaient à
        // faire échouer un test qui ne disait rien de faux sur le code.
        //
        // La date se pose ici, juste avant le second clic : il ne reste entre elle et la
        // lecture de l'horloge que le déplacement du curseur, qui ne dure rien.
        if let Some(last) = &mut app.last_click {
            last.at_ms = app.click_epoch.elapsed().as_millis() as i64 - elapsed_ms as i64;
        }
        click_at(&mut app, sx, sy);
        assert_eq!(
            app.editing_session.is_some(),
            opens,
            "second clic à {elapsed_ms} ms"
        );
    }
}

/// § 7.3 — un clic maintenu sur le vide ne devient une sélection élastique qu'au-delà de
/// 4 px de déplacement écran ; en deçà, rien n'est sélectionné. Et la sélection est en
/// boîtes englobantes : un nœud que le rectangle touche est pris.
#[test]
fn test_the_rubberband_needs_more_than_four_pixels_and_selects_by_bounding_box() {
    let mut app = canvas_app();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_image(&board, BoardImage::new("I1", 300.0, 0.0, 100.0, 100.0));
    app.store.clear_selection();
    render(&mut app);
    // Du vide, loin de l'image — et sous la bande du haut, qui prend tout clic (VIDE-1).
    let (ex, ey) = screen_of(&app, -400.0, -200.0);

    // 4 px tout juste : pas une sélection.
    app.handle_cursor_moved(PhysicalPosition::new(ex, ey));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_cursor_moved(PhysicalPosition::new(ex + 4.0, ey + 4.0));
    app.handle_mouse_up(MouseButton::Left);
    assert!(
        app.store.selected_image_ids.is_empty(),
        "4 px : un clic, pas un lasso"
    );

    // Un rectangle qui effleure le coin de l'image la prend.
    let (cx, cy) = screen_of(&app, 251.0, -49.0); // juste dans le coin haut-gauche de I1
    app.handle_cursor_moved(PhysicalPosition::new(ex, ey));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_cursor_moved(PhysicalPosition::new(cx, cy));
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(
        app.store.selected_image_ids,
        vec!["I1".to_string()],
        "sélection par boîte englobante"
    );
}

/// § 7.1 — la molette ne dépasse ni ×256 (le zoom maximal du modèle, déduit de sa précision,
/// fiche 72 — c'était ×20) ni ×50 dézoomé (0,02), plus étroit que le modèle.
#[test]
fn test_the_wheel_zoom_is_bounded_between_0_02_and_256() {
    use winit::event::MouseScrollDelta;
    let mut app = canvas_app();
    assert_eq!(
        crate::interactions::pan_zoom::WHEEL_SCALE_RANGE,
        (0.02, 256.0)
    );
    let scale = |app: &GlucoseApp| app.store.active_board().unwrap().viewport.scale;

    // Un geste ne deplace plus la camera lui-meme : il contracte une DETTE, dont chaque image
    // rembourse une fraction (voir `interactions::elan`). Et le pas de cette fraction vient de
    // ce que l'ECRAN a montre (voir `horloge`) : jouer une image demande donc de presenter la
    // precedente, exactement comme la boucle le fait. Sans cela le pas vaut zero et rien
    // n'avance -- ce que ce test a constate le jour ou l'horloge est arrivee.
    //
    // Les instants sont simules, jamais dormis : neuf cents millisecondes de sommeil pour
    // verifier deux bornes de zoom sont neuf cents millisecondes de perdues a chaque build.
    let mut horloge = std::time::Instant::now();
    let geste =
        |app: &mut GlucoseApp, horloge: &mut std::time::Instant, sens: f32, combien: usize| {
            for _ in 0..combien {
                app.handle_mouse_wheel(MouseScrollDelta::LineDelta(0.0, sens));
                *horloge += std::time::Duration::from_millis(1);
                app.horloge.presentee(*horloge, true);
                app.appliquer_l_elan(1280, 720);
            }
        };
    geste(&mut app, &mut horloge, 1.0, 300);
    assert_eq!(scale(&app), 256.0, "zoom avant borné");
    geste(&mut app, &mut horloge, -1.0, 600);
    assert_eq!(scale(&app), 0.02, "zoom arrière borné");
}

// ── Les dossiers : créer, entrer, remonter ───────────────────────────────────

/// Termine sur-le-champ le vol de caméra en cours, s'il y en a un.
///
/// Entrer dans un dossier plonge la caméra pendant 400 ms avant de basculer (fiche 07 § 1) :
/// un test qui vérifie l'arrivée doit faire passer ce temps, et le faire passer d'un coup
/// plutôt que d'attendre pour de vrai.
fn finish_flight(app: &mut GlucoseApp) {
    app.animator.skip(&mut app.store);
}

/// Pose le curseur au point monde `(wx, wy)` et clique.
fn click_world(app: &mut GlucoseApp, wx: f64, wy: f64) {
    let vp = app.store.viewport();
    let (sx, sy) = vp.vers_l_ecran((wx, wy));
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);
}

/// **L'outil Dossier crée un dossier.** Il se contentait d'un toast « Dossier » : un bouton qui
/// annonce ce qu'il n'a pas fait, ce que la fiche 11 § A.2 interdit.
#[test]
fn test_the_folder_tool_actually_creates_a_folder() {
    let mut app = GlucoseApp::new();
    let avant = app
        .store
        .active_board()
        .map(|b| b.folders.len())
        .unwrap_or(0);
    let boards_avant = app.store.project.boards.len();

    app.ui.active_tool = ActiveTool::Folder;
    click_world(&mut app, 600.0, 400.0);

    let board = app.store.active_board().expect("un tableau");
    assert_eq!(board.folders.len(), avant + 1, "le dossier existe");
    let f = board.folders.last().expect("le dossier");
    assert_eq!((f.x, f.y), (600.0, 400.0), "posé sous le curseur");
    assert_eq!((f.width, f.height), NEW_CONTAINER_SIZE);
    assert!(
        !f.child_board_id.is_empty(),
        "et son tableau enfant est créé"
    );
    assert_eq!(app.store.project.boards.len(), boards_avant + 1);

    // R1 — le geste est annulable, et il ne laisse rien derrière lui.
    assert!(app.store.undo(), "la création s'annule");
    assert_eq!(
        app.store.active_board().map(|b| b.folders.len()),
        Some(avant)
    );
}

/// **Un double-clic sur un dossier y entre.** Le store savait le faire — `try_enter_folder`,
/// testé — et aucun geste ne l'appelait.
#[test]
fn test_double_clicking_a_folder_enters_it() {
    let mut app = GlucoseApp::new();
    app.ui.active_tool = ActiveTool::Folder;
    click_world(&mut app, 600.0, 400.0);
    let (folder_id, child) = {
        let f = app
            .store
            .active_board()
            .and_then(|b| b.folders.last())
            .expect("le dossier");
        (f.id.clone(), f.child_board_id.clone())
    };
    let racine = app.store.project.active_board_id.clone();

    // Un premier clic au milieu du dossier sélectionne, il n'entre pas.
    click_world(&mut app, 700.0, 500.0);
    assert_eq!(
        app.store.selected_folder_ids.to_vec(),
        std::slice::from_ref(&folder_id)
    );
    assert_eq!(
        app.store.project.active_board_id, racine,
        "un seul clic n'ouvre rien"
    );

    // Le second, au même endroit et dans les temps, lance la plongée.
    click_world(&mut app, 700.0, 500.0);
    assert!(
        app.animator.is_running(),
        "la caméra plonge avant de basculer"
    );
    assert_eq!(
        app.store.project.active_board_id, racine,
        "on est encore dans le parent"
    );
    finish_flight(&mut app);
    assert_eq!(
        app.store.project.active_board_id, child,
        "le tableau enfant est actif"
    );
    assert_eq!(
        app.store.folder_path().len(),
        2,
        "on est descendu d'un cran"
    );
}

/// Entrer dans un dossier n'est pas une modification du document : la navigation ne touche
/// jamais à la pile d'annulation (loi UNDO-1).
#[test]
fn test_entering_a_folder_is_not_an_undoable_edit() {
    let mut app = GlucoseApp::new();
    app.ui.active_tool = ActiveTool::Folder;
    click_world(&mut app, 600.0, 400.0);
    let profondeur_pile = app.store.journal.depth();

    click_world(&mut app, 700.0, 500.0);
    click_world(&mut app, 700.0, 500.0);
    finish_flight(&mut app);
    assert_eq!(app.store.folder_path().len(), 2, "on est bien entré");
    assert_eq!(
        app.store.journal.depth(),
        profondeur_pile,
        "et la pile n'a pas bougé"
    );
}

/// **Cliquer le fil d'Ariane ramène en arrière.** Sans lui, entrer dans un dossier était un
/// aller sans retour visible.
#[test]
fn test_clicking_the_breadcrumb_goes_back_up() {
    let mut app = GlucoseApp::new();
    app.ui.active_tool = ActiveTool::Folder;
    click_world(&mut app, 600.0, 400.0);
    let racine = app.store.project.active_board_id.clone();
    click_world(&mut app, 700.0, 500.0);
    click_world(&mut app, 700.0, 500.0);
    finish_flight(&mut app);
    assert_ne!(app.store.project.active_board_id, racine, "on est entré");

    // Le premier segment du fil : la racine du projet.
    let segs = crate::ui::breadcrumb::layout_breadcrumb(
        &app.store,
        &app.renderer.typography,
        crate::ui::breadcrumb::coin(&app.ui),
        app.ui.scale_factor,
    );
    let seg = segs.first().expect("le fil est affiché");
    let (cx, cy) = (
        (seg.rect.0 + seg.rect.2 / 2.0) as f64,
        (seg.rect.1 + seg.rect.3 / 2.0) as f64,
    );
    app.handle_cursor_moved(PhysicalPosition::new(cx, cy));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);

    assert_eq!(
        app.store.project.active_board_id, racine,
        "on est remonté à la racine"
    );
    assert_eq!(app.store.folder_path().len(), 1);
}

/// **Un clic pendant la plongée abrège l'animation.** Quelqu'un de pressé arrive tout de
/// suite ; le clic est consommé plutôt que de viser au hasard dans le tableau d'arrivée.
#[test]
fn test_a_click_during_the_dive_cuts_it_short() {
    let mut app = GlucoseApp::new();
    app.ui.active_tool = ActiveTool::Folder;
    click_world(&mut app, 600.0, 400.0);
    let child = app
        .store
        .active_board()
        .and_then(|b| b.folders.last())
        .map(|f| f.child_board_id.clone())
        .expect("le dossier");

    click_world(&mut app, 700.0, 500.0);
    click_world(&mut app, 700.0, 500.0);
    assert!(app.animator.is_running(), "la plongée est en cours");

    // Un clic n'importe où pendant la plongée.
    app.handle_cursor_moved(PhysicalPosition::new(50.0, 700.0));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_mouse_up(MouseButton::Left);

    assert!(!app.animator.is_running(), "elle est finie");
    assert_eq!(
        app.store.project.active_board_id, child,
        "et l'on est arrivé"
    );
    assert!(
        app.store.selected_image_ids.is_empty() && app.store.selected_annotation_ids.is_empty(),
        "le clic n'a rien sélectionné dans le tableau d'arrivée"
    );
}

/// Le cadre d'un panneau ouvert, tel que son module de mise en page l'attend.
fn cadre_de(panel: &crate::dock::PanelLayoutBox, scale: f32) -> ScaledRect {
    panel.contenu(scale)
}

/// **Survoler la barre ne redessine que quand le survol change** (fiche 29 § 4.4).
///
/// Chaque mouvement du pointeur au-dessus de la barre refaisait l'image entière, pour des
/// pixels identiques tant qu'il restait sur le même bouton ; et le quitter ne redessinait
/// rien, si bien qu'un bouton restait éclairé sous un pointeur parti.
#[test]
fn test_survoler_la_barre_ne_redessine_que_quand_le_survol_change() {
    use crate::salissure::Salissure;
    let mut app = GlucoseApp::new();
    let barre = layout_topbar(SCREEN.0, &app.ui, &app.renderer.typography, 0);
    let (a, b) = (&barre.buttons[0], &barre.buttons[1]);
    let mut bouger = |x: f32, y: f32| {
        app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), f64::from(y)));
        app.prendre_la_salissure()
    };
    let milieu = a.y + a.h / 2.0;
    assert_eq!(
        bouger(a.x + 2.0, milieu),
        Salissure::Tout,
        "entrer sur un bouton l'eclaire"
    );
    assert_eq!(
        bouger(a.x + 3.0, milieu),
        Salissure::Rien,
        "sur le meme bouton, rien ne change"
    );
    assert_eq!(
        bouger(b.x + 2.0, milieu),
        Salissure::Tout,
        "un autre bouton : le survol change"
    );
    assert_eq!(
        bouger(400.0, 500.0),
        Salissure::Tout,
        "quitter la barre eteint le bouton"
    );
    assert_eq!(
        bouger(401.0, 500.0),
        Salissure::Rien,
        "et survoler le canevas ne redessine rien"
    );
}

/// **La Time Machine a son bouton** : l'utilisateur la cherchait dans la barre, elle n'était
/// qu'au clavier (`Ctrl+H`). Un clic l'ouvre, un second la ferme.
#[test]
fn test_le_bouton_time_machine_ouvre_et_ferme_le_panneau() {
    let mut app = GlucoseApp::new();
    click_topbar(&mut app, UiAction::ToggleTimeMachine);
    assert!(app.dock_manager.is_open(TabId::Temps));
    click_topbar(&mut app, UiAction::ToggleTimeMachine);
    assert!(!app.dock_manager.is_open(TabId::Temps));
}

/// **La barre tient toujours dans la fenêtre** : ses libellés cèdent la place quand il le faut,
/// et seulement alors — la densité se mesure, elle ne se choisit plus à des largeurs écrites
/// en dur. Aucun bouton ne dépasse le bord, et la plus large des fenêtres garde tous ses
/// libellés.
#[test]
fn test_la_barre_tient_dans_toute_fenetre() {
    let app = GlucoseApp::new();
    let mut libelles_avant = usize::MAX;
    for largeur in [2400.0f32, 1800.0, 1440.0, 1280.0, 1100.0, 1000.0, 900.0] {
        let barre = layout_topbar(largeur, &app.ui, &app.renderer.typography, 132);
        let bord = barre
            .buttons
            .iter()
            .map(|b| b.x + b.w)
            .fold(0.0f32, f32::max);
        assert!(bord <= largeur, "{largeur} px : un bouton sort à {bord}");
        let libelles = barre.buttons.iter().filter(|b| !b.label.is_empty()).count();
        assert!(
            libelles <= libelles_avant,
            "plus étroit, jamais plus de libellés"
        );
        libelles_avant = libelles;
        if largeur == 2400.0 {
            assert!(
                barre
                    .buttons
                    .iter()
                    .filter(|b| !b.is_tool)
                    .all(|b| !b.label.is_empty()),
                "une fenêtre large garde tous ses libellés"
            );
        }
    }
}

/// **TITRE-1 — un rectangle qui ne touche que le nom d'une membrane la prend** : la sélection
/// élastique regarde l'encre, et le titre d'une grande membrane, posé au-dessus de son bord, en
/// est. Le rectangle reste au-dessus de la boîte de la membrane.
#[test]
fn test_titre_1_le_rectangle_qui_touche_le_titre_prend_la_membrane() {
    use glucose_core::types::Annotation;
    let mut app = canvas_app();
    let board = app.store.project.active_board_id.clone();
    let mut m = Annotation::membrane("M", 0.0, 0.0, 3200.0, 2400.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some("Eau".to_string());
    }
    app.store.add_annotation(&board, m);
    app.store.clear_selection();
    let titre = glucose_core::membrane_titre::elevation(3200.0, 2400.0);
    let (x1, y1) = screen_of(&app, 100.0, -titre * 0.8);
    let (x2, y2) = screen_of(&app, 900.0, -titre * 0.2);
    app.selection_box = Some((x1, y1, x2, y2));
    app.finish_selection_box();
    assert_eq!(
        app.store.selected_annotation_ids.to_vec(),
        vec!["M".to_string()]
    );
}

/// Un écran de PC courant, plus large que [`SCREEN`] : la barre y tient avec ses libellés.
const ECRAN_LARGE: (f32, f32) = (1920.0, 1080.0);

/// **BARRE-2 — avec les boutons de la fenêtre, ce que l'œil voit est ce que le clic actionne.**
/// Sa capture du 17/11 : *« AUCUN bouton n'est accessible sur Windows »*. Le dessin retirait
/// la place de réduire, agrandir et fermer ; le clic ne la retirait pas. Chaque bouton
/// **dessiné** doit répondre à un clic en son centre, à toutes les échelles et largeurs où la
/// barre tient.
#[test]
fn test_barre_2_avec_les_boutons_de_la_fenetre_chaque_bouton_dessine_repond_a_son_clic() {
    let mut essayes = 0;
    for echelle in [1.0_f32, 1.25, 1.5, 2.0] {
        for largeur in [1280.0_f32, 1440.0, 1920.0, 2560.0, 3840.0] {
            let mut app = GlucoseApp::new();
            app.ui.cadre_maison = true;
            app.ui.scale_factor = echelle;
            let typo = &app.renderer.typography;
            crate::ui::rail::decider(&mut app.ui, typo, &app.store, largeur);
            let barre = crate::ui::bande::la_barre(largeur, &app.ui, typo, 0);
            for b in &barre.buttons {
                let centre = (b.x + b.w / 2.0, b.y + b.h / 2.0);
                let clic = crate::ui::handle_ui_click(
                    centre.0,
                    centre.1,
                    largeur,
                    1080.0,
                    &app.store,
                    &mut app.ui,
                    typo,
                );
                assert_eq!(
                    clic,
                    Some(b.action.clone()),
                    "{:?} dessiné en {centre:?}, à {echelle} et {largeur} px",
                    b.action
                );
                essayes += 1;
            }
        }
    }
    assert!(
        essayes > 100,
        "{essayes} boutons seulement : la barre a-t-elle disparu ?"
    );
}

/// **BARRE-2, par la vraie souris** : les tiroirs de droite — ceux que le décalage rendait
/// inaccessibles — s'ouvrent au clic sur leur dessin, la fenêtre à 125 % avec ses trois boutons,
/// et aucun clic ne commence de sélection sur le canevas.
#[test]
fn test_barre_2_par_la_souris_les_tiroirs_de_droite_s_ouvrent_avec_les_boutons_de_la_fenetre() {
    let mut app = GlucoseApp::new();
    app.ui.cadre_maison = true;
    app.ui.scale_factor = 1.25;
    for (action, tiroir) in [
        (UiAction::ToggleDomains, TabId::Domains),
        (UiAction::TogglePreset, TabId::Preset),
        (UiAction::TogglePlugins, TabId::Plugins),
    ] {
        let barre = crate::ui::bande::la_barre(ECRAN_LARGE.0, &app.ui, &app.renderer.typography, 0);
        let b = barre
            .buttons
            .iter()
            .find(|b| b.action == action)
            .unwrap_or_else(|| panic!("{action:?} est dessiné"));
        let centre = (f64::from(b.x + b.w / 2.0), f64::from(b.y + b.h / 2.0));
        app.handle_cursor_moved(PhysicalPosition::new(centre.0, centre.1));
        app.handle_mouse_down(MouseButton::Left, ECRAN_LARGE.0, ECRAN_LARGE.1);
        app.handle_mouse_up(MouseButton::Left);
        assert!(
            app.dock_manager.is_open(tiroir),
            "{action:?} ouvre {tiroir:?}"
        );
        assert!(
            app.selection_box.is_none(),
            "aucune sélection sur le canevas"
        );
    }
}

/// **VIDE-1 — un appui dans le vide de la bande ne touche pas au canevas** : ni sélection
/// élastique, ni vue déplacée, même quand la main remonte au bord de la fenêtre. Avant, le vide
/// entre deux boutons, ou à côté des onglets, commençait une sélection que le défilement au bord
/// emportait vers le haut.
#[test]
fn test_vide_1_un_appui_dans_le_vide_de_la_bande_ne_commence_rien_sur_le_canevas() {
    let mut app = GlucoseApp::new();
    let barre = crate::ui::bande::la_barre(ECRAN_LARGE.0, &app.ui, &app.renderer.typography, 0);
    let mut bords: Vec<(f32, f32)> = barre.buttons.iter().map(|b| (b.x, b.x + b.w)).collect();
    bords.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Le plus grand vide de la barre : entre le groupe de gauche et celui de droite.
    let (fin, debut) = bords
        .windows(2)
        .map(|p| (p[0].1, p[1].0))
        .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
        .expect("des boutons");
    assert!(debut - fin > 50.0, "un vide entre les deux groupes");
    let (haut_barre, haut_onglets) = (app.ui.topbar_height(), app.ui.tabs_height());
    let vides = [
        ((fin + debut) / 2.0, haut_barre / 2.0),
        (ECRAN_LARGE.0 - 40.0, haut_barre + haut_onglets / 2.0),
    ];
    let vue = app.store.viewport();
    for (x, y) in vides {
        app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), f64::from(y)));
        app.handle_mouse_down(MouseButton::Left, ECRAN_LARGE.0, ECRAN_LARGE.1);
        assert!(
            app.selection_box.is_none(),
            "un appui en ({x}, {y}) commence une sélection"
        );
        app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), 1.0));
        app.handle_mouse_up(MouseButton::Left);
        assert!(app.selection_box.is_none());
        assert!(!app.is_panning);
    }
    assert_eq!(app.store.viewport(), vue, "la vue n'a pas bougé");
}

/// **TIROIR-4 — un tiroir s'ouvre du côté de son bouton**, par la souris sur la vraie bande :
/// chacun des sept, ouvert par son bouton, est collé au bord du côté du **groupe** de la bande où
/// son bouton est dessiné — celui de gauche, ou celui de droite, qui commence à « Collaborer ».
/// Pas la moitié de l'écran : à 1440 pixels, le groupe de gauche la dépasse (Storyboard à 724),
/// et un tiroir changerait de côté avec la largeur de la fenêtre (sa capture du 17/11 : la Time Machine, bouton à gauche, s'ouvrait à
/// droite ; Domaines, à droite, s'ouvrait à gauche).
#[test]
fn test_tiroir_4_chaque_tiroir_s_ouvre_du_cote_de_son_bouton() {
    for (action, tab) in [
        (UiAction::Organize, TabId::Organize),
        (UiAction::ToggleTimer, TabId::Pomodoro),
        (UiAction::ToggleTimeMachine, TabId::Temps),
        (UiAction::ToggleStoryboard, TabId::Storyboard),
        (UiAction::TogglePlugins, TabId::Plugins),
        (UiAction::TogglePreset, TabId::Preset),
        (UiAction::ToggleDomains, TabId::Domains),
    ] {
        let mut app = GlucoseApp::new();
        click_topbar(&mut app, action.clone());
        assert!(
            app.dock_manager.is_open(tab),
            "{tab:?} s'ouvre par son bouton"
        );
        let barre = layout_topbar(SCREEN.0, &app.ui, &app.renderer.typography, 0);
        let bouton = barre
            .buttons
            .iter()
            .find(|b| b.action == action)
            .expect("le bouton");
        let ecran = app.screen_frame(SCREEN.0, SCREEN.1);
        let tiroir = crate::dock::places(&app.dock_manager, &app.store, ecran)
            .into_iter()
            .find(|b| b.tab == tab)
            .expect("posé");
        let collaborer = barre
            .buttons
            .iter()
            .find(|b| b.action == UiAction::ToggleCollab)
            .expect("Collaborer ouvre le groupe de droite");
        let colle = if bouton.x < collaborer.x {
            tiroir.x == 0.0
        } else {
            (tiroir.x + tiroir.width - SCREEN.0).abs() < 0.01
        };
        assert!(
            colle,
            "{tab:?} : son bouton est à {}, son tiroir à {}",
            bouton.x, tiroir.x
        );
    }
}

/// **DOSSIER-2 — le rectangle de sélection prend aussi les dossiers** (demande du 22/11 : *« le
/// rectangle de sélection oublie les dossiers »*), par la vraie souris : presser sur le vide,
/// glisser par-dessus un dossier et un texte, relâcher — les deux sont choisis.
#[test]
fn test_dossier_2_le_rectangle_prend_le_dossier_par_la_vraie_souris() {
    let mut app = canvas_app();
    app.ui.active_tool = ActiveTool::Folder;
    click_world(&mut app, 600.0, 400.0);
    let dossier = app
        .store
        .active_board()
        .and_then(|b| b.folders.last())
        .map(|f| f.id.clone())
        .expect("le dossier");
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        glucose_core::types::Annotation::text("t", 650.0 + NEW_CONTAINER_SIZE.0, 420.0, "à côté"),
    );
    app.ui.active_tool = ActiveTool::Select;
    app.store.clear_selection();

    let (x1, y1) = screen_of(&app, 500.0, 300.0);
    let (x2, y2) = screen_of(
        &app,
        900.0 + NEW_CONTAINER_SIZE.0,
        500.0 + NEW_CONTAINER_SIZE.1,
    );
    app.handle_cursor_moved(PhysicalPosition::new(x1, y1));
    app.handle_mouse_down(MouseButton::Left, SCREEN.0, SCREEN.1);
    app.handle_cursor_moved(PhysicalPosition::new((x1 + x2) / 2.0, (y1 + y2) / 2.0));
    app.handle_cursor_moved(PhysicalPosition::new(x2, y2));
    app.handle_mouse_up(MouseButton::Left);

    assert_eq!(
        app.store.selected_folder_ids.to_vec(),
        vec![dossier],
        "le dossier est pris"
    );
    assert_eq!(
        app.store.selected_annotation_ids.to_vec(),
        vec!["t".to_string()],
        "et le texte"
    );
}

/// **Un lecteur voit éteints les boutons qui écrivent** (LECTEUR-1, fiche 193) : les cinq outils
/// qui posent, Images et Ordonner ; un clic dit pourquoi et ne choisit rien ; les autres marchent.
#[test]
fn lecteur_1_les_boutons_qui_ecrivent_sont_eteints() {
    let mut app = GlucoseApp::new();
    app.ui.synchro = Some(crate::ui::Synchro::Regarde);
    let layout = layout_topbar(SCREEN.0, &app.ui, &app.renderer.typography, 0);
    let eteints: Vec<UiAction> = (layout.buttons.iter())
        .filter(|b| b.eteint)
        .map(|b| b.action.clone())
        .collect();
    assert_eq!(eteints.len(), 8, "{eteints:?}");
    let pale = layout
        .buttons
        .iter()
        .find(|b| b.eteint)
        .map(|b| b.etat(true));
    assert!(
        pale.is_some_and(|e| !e.hover),
        "un bouton éteint ne s'allume pas"
    );
    let avant = app.ui.active_tool;
    click_topbar(&mut app, UiAction::SelectTool(ActiveTool::Text));
    assert_eq!(app.ui.active_tool, avant, "l'outil n'est pas choisi");
    let dit = app.ui.toast_message().map(|t| t.to_string());
    assert!(dit.is_some_and(|t| t.contains("regardes seulement")));
    click_topbar(&mut app, UiAction::SelectTool(ActiveTool::Pan));
    assert_eq!(app.ui.active_tool, ActiveTool::Pan, "la main marche");

    app.ui.synchro = None;
    let layout = layout_topbar(SCREEN.0, &app.ui, &app.renderer.typography, 0);
    assert!(
        !layout.buttons.iter().any(|b| b.eteint),
        "seul, rien n'est éteint"
    );
}
