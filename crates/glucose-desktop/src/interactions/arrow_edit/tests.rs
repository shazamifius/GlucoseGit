//! Les coudes d'une flèche : poser, déplacer, retirer — et ce que le clic doit atteindre.

use super::*;
use glucose_core::types::Annotation;

fn app_avec_fleche() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    app.store
        .add_annotation(&board, Annotation::arrow("a", 0.0, 0.0, 400.0, 0.0));
    app.store.set_selected_annotation_ids(vec!["a".into()]);
    app.store.journal.clear();
    app
}

fn coudes(app: &GlucoseApp) -> Vec<(f64, f64)> {
    app.store
        .active_board()
        .and_then(|b| b.annotations.iter().find(|a| a.id() == "a").cloned())
        .map(|a| match a {
            Annotation::Arrow { waypoints, .. } => waypoints.iter().map(|p| (p.x, p.y)).collect(),
            _ => Vec::new(),
        })
        .unwrap_or_default()
}

/// Une flèche droite n'a aucun coude : le milieu de son unique tronçon, et ses deux bouts
/// (BOUT-1).
#[test]
fn test_arrow_3_a_straight_arrow_offers_one_midpoint_and_no_bend() {
    let app = app_avec_fleche();
    let board = app.store.active_board().expect("un board");
    let fleche = &board.annotations[0];
    let poignees = arrow::handles(fleche, |id: &str| arrow::node_rect(board, id));

    assert_eq!(poignees.len(), 3);
    assert_eq!(poignees[0].kind, HandleKind::Midpoint(0));
    assert_eq!(poignees[0].at, (200.0, 0.0), "le milieu du tronçon");
    assert_eq!(poignees[1].kind, HandleKind::Extremite(Extremite::Depart));
    assert_eq!(poignees[1].at, (0.0, 0.0), "son départ");
    assert_eq!(poignees[2].kind, HandleKind::Extremite(Extremite::Arrivee));
    assert_eq!(poignees[2].at, (400.0, 0.0), "son arrivée");
}

/// **Plie la flèche en son milieu, et y laisse le coude** : la main part, puis revient.
fn plier(app: &mut GlucoseApp) {
    app.begin_arrow_bend(200.0, 0.0);
    app.update_bend(200.0, 40.0);
    app.update_bend(200.0, 0.0);
    app.finish_bend();
}

/// Tirer un milieu y pose un coude, tenu sous la main.
///
/// C'est DRAW-1 appliqué à un coude : l'objet naît sous la main et la suit. Glucose Tauri
/// demande de relâcher puis de reprendre ; ici un seul mouvement suffit.
#[test]
fn test_arrow_3_pressing_a_midpoint_inserts_a_bend_and_grabs_it() {
    let mut app = app_avec_fleche();
    assert!(app.begin_arrow_bend(200.0, 0.0), "le clic est consommé");

    assert!(coudes(&app).is_empty(), "un appui ne plie pas encore");
    assert!(app.bend_session.is_some(), "mais le geste est tenu");
    app.update_bend(203.0, 3.0);
    assert!(coudes(&app).is_empty(), "une main qui tremble non plus");

    app.update_bend(200.0, 120.0);
    assert_eq!(coudes(&app), vec![(200.0, 120.0)], "il suit la main");

    app.finish_bend();
    assert!(app.bend_session.is_none());
}

/// Tout le geste — insertion et glisser — tient dans **une** entrée d'annulation.
#[test]
fn test_arrow_3_the_whole_gesture_undoes_in_one_step() {
    let mut app = app_avec_fleche();
    app.begin_arrow_bend(200.0, 0.0);
    app.update_bend(200.0, 50.0);
    app.update_bend(200.0, 90.0);
    app.update_bend(210.0, 120.0);
    app.finish_bend();
    assert_eq!(coudes(&app).len(), 1);

    app.store.undo();
    assert!(
        coudes(&app).is_empty(),
        "un seul Ctrl+Z doit défaire le coude entier, pas un pixel de son glisser"
    );
}

/// Un coude posé crée deux tronçons, donc deux nouveaux milieux : on peut plier encore.
#[test]
fn test_arrow_3_a_bend_splits_the_segment_into_two_offers() {
    let mut app = app_avec_fleche();
    app.begin_arrow_bend(200.0, 0.0);
    app.update_bend(200.0, 100.0);
    app.finish_bend();

    let board = app.store.active_board().expect("un board");
    let fleche = &board.annotations[0];
    let poignees = arrow::handles(fleche, |id: &str| arrow::node_rect(board, id));
    let milieux = poignees
        .iter()
        .filter(|h| matches!(h.kind, HandleKind::Midpoint(_)))
        .count();
    let plis = poignees
        .iter()
        .filter(|h| matches!(h.kind, HandleKind::Bend(_)))
        .count();
    assert_eq!((milieux, plis), (2, 1));
}

/// Un double-clic sur un coude le retire : on déplie du geste qui a plié.
///
/// Le double-clic porte sur **la même chose** : poser un coude puis cliquer dessus ne fait
/// pas deux clics sur ce coude, puisque le premier visait un milieu. Il faut donc bien
/// deux clics sur le coude lui-même, ce qui est exactement le geste qu'une main fait.
#[test]
fn test_arrow_3_a_double_click_on_a_bend_removes_it() {
    let mut app = app_avec_fleche();
    plier(&mut app);
    assert_eq!(coudes(&app).len(), 1);

    // Premier clic du double : il reprend le coude.
    app.begin_arrow_bend(200.0, 0.0);
    app.finish_bend();
    assert_eq!(coudes(&app).len(), 1, "un clic seul ne retire rien");

    // Second clic, au même endroit et dans la foulée : il le retire.
    app.begin_arrow_bend(200.0, 0.0);
    assert!(coudes(&app).is_empty(), "le double-clic retire le coude");
    assert!(
        app.bend_session.is_none(),
        "et n'ouvre surtout pas un glisser sur un coude qui n'existe plus"
    );
}

/// Deux clics **éloignés dans le temps** ne sont pas un double-clic : le second reprend le
/// coude au lieu de le retirer.
#[test]
fn test_arrow_3_two_clicks_far_apart_in_time_do_not_remove_the_bend() {
    let mut app = app_avec_fleche();
    plier(&mut app);

    // Reculer l'origine du temps vieillit le clic précédent sans faire dormir le test.
    app.click_epoch -= std::time::Duration::from_secs(5);
    app.begin_arrow_bend(200.0, 0.0);
    assert_eq!(coudes(&app).len(), 1, "le coude est repris, pas retiré");
    assert!(app.bend_session.is_some());
}

/// Loin de toute poignée, le clic n'est pas consommé : il retourne à la sélection.
#[test]
fn test_arrow_3_a_click_away_from_any_handle_is_not_taken() {
    let mut app = app_avec_fleche();
    assert!(!app.begin_arrow_bend(200.0, 400.0));
    assert!(app.bend_session.is_none());
    assert!(coudes(&app).is_empty());
}

/// Une flèche **non sélectionnée** n'a pas de poignée : rien ne s'attrape sur elle.
///
/// Sans quoi le canevas serait couvert de disques, et un clic près d'une flèche quelconque
/// la plierait au lieu de la prendre.
#[test]
fn test_arrow_3_an_unselected_arrow_offers_no_handle() {
    let mut app = app_avec_fleche();
    app.store.clear_selection();
    assert!(!app.begin_arrow_bend(200.0, 0.0));
    assert!(coudes(&app).is_empty());
}

/// La poignée d'un coude l'emporte sur celle d'un milieu, même quand elles se touchent.
///
/// Un coude fraîchement posé au milieu d'un tronçon est à zéro distance des deux milieux
/// qu'il vient de créer. Sans préférence pour le coude, le reprendre en insérerait un
/// second par-dessus le premier.
#[test]
fn test_arrow_3_a_bend_wins_over_a_midpoint_that_touches_it() {
    let mut app = app_avec_fleche();
    plier(&mut app);
    app.click_epoch -= std::time::Duration::from_secs(5);

    app.begin_arrow_bend(200.0, 0.0);
    assert_eq!(
        coudes(&app).len(),
        1,
        "reprendre un coude ne doit pas en poser un second"
    );
    assert_eq!(
        app.bend_session.as_ref().map(|s| s.bend),
        Some(0),
        "et c'est bien le coude existant qui est tenu"
    );
}

/// **DPI-1 — à 150 %, une poignée de flèche se prend une fois et demie plus loin** : ses seize
/// pixels de prise sont logiques, et en valent vingt-quatre à l'écran. Un appui à vingt pixels
/// du milieu la manque à 100 %, et la prend à 150 %.
#[test]
fn test_dpi_1_la_prise_d_une_poignee_suit_la_densite() {
    for (densite, attendu) in [(1.0, false), (1.5, true)] {
        let mut app = app_avec_fleche();
        app.ui.scale_factor = densite;
        app.une_image_sans_fenetre((800, 600));
        let vp = app.store.viewport();
        // Le milieu est en (200, 0) dans le monde ; vingt pixels d'écran plus bas.
        let prise = app.arrow_handle_at(200.0, 20.0 / vp.scale);
        assert_eq!(prise.is_some(), attendu, "à la densité {densite}");
    }
}

/// **Essai du 26/09 : un coude créé ne se déplace pas** — par le vrai chemin de la souris, à
/// 150 %, une membrane sous la flèche.
///
/// On prend la flèche d'un clic ; puis, plus lentement qu'un double-clic, on appuie sur son
/// losange : le coude naît et suit la main. Au relâchement, la flèche doit être **encore**
/// sélectionnée — sans quoi ses poignées disparaissent, et le coude reste là, sans prise. Puis
/// on reprend le coude, et il suit encore.
#[test]
fn test_fleche_un_coude_cree_se_reprend() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    const ECRAN: (f32, f32) = (1440.0, 900.0);
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.viewport.x = 300.0;
        b.viewport.y = 400.0;
    }
    app.ui.scale_factor = 1.5;
    app.store.add_annotation(
        &board,
        Annotation::membrane("m", -100.0, -150.0, 600.0, 300.0),
    );
    app.store
        .add_annotation(&board, Annotation::arrow("a", 0.0, 0.0, 400.0, 0.0));
    app.store.clear_selection();
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
    let ecran = |app: &GlucoseApp, (x, y): (f64, f64)| app.store.viewport().vers_l_ecran((x, y));
    let aller = |app: &mut GlucoseApp, p: (f64, f64)| {
        app.handle_cursor_moved(PhysicalPosition::new(p.0, p.1));
    };
    let glisser = |app: &mut GlucoseApp, de: (f64, f64), a: (f64, f64)| {
        aller(app, de);
        app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
        aller(app, a);
        app.handle_mouse_up(MouseButton::Left);
    };

    // Un clic sur la flèche, près de son milieu : elle est prise.
    let pres_du_milieu = ecran(&app, (190.0, 0.0));
    glisser(&mut app, pres_du_milieu, pres_du_milieu);
    assert_eq!(app.store.selected_annotation_ids.to_vec(), vec!["a"]);

    // Plus tard, un appui sur le losange du milieu, tiré vers le bas.
    app.click_epoch -= std::time::Duration::from_millis(600);
    let milieu = ecran(&app, (200.0, 0.0));
    let plus_bas = ecran(&app, (200.0, 80.0));
    glisser(&mut app, milieu, plus_bas);
    assert_eq!(coudes(&app), vec![(200.0, 80.0)], "le coude suit la main");
    assert_eq!(
        app.store.selected_annotation_ids.to_vec(),
        vec!["a"],
        "la flèche doit rester prise : sans elle, ses poignées disparaissent"
    );

    // Bouton levé, la souris qui passe ne l'emporte plus : le geste s'est refermé.
    let ailleurs = ecran(&app, (320.0, 200.0));
    aller(&mut app, ailleurs);
    assert_eq!(coudes(&app), vec![(200.0, 80.0)], "le geste est refermé");

    // Et le coude se reprend.
    app.click_epoch -= std::time::Duration::from_millis(600);
    let encore = ecran(&app, (260.0, 120.0));
    glisser(&mut app, plus_bas, encore);
    assert_eq!(coudes(&app), vec![(260.0, 120.0)], "le coude se reprend");

    // Un simple clic sur un losange, sans bouger, plus lent qu'un double-clic : rien ne se plie
    // (fiche 654), et la flèche reste prise — le relâchement au même endroit n'est pas un re-clic.
    app.click_epoch -= std::time::Duration::from_millis(600);
    let second_milieu = ecran(&app, (330.0, 60.0));
    glisser(&mut app, second_milieu, second_milieu);
    assert_eq!(coudes(&app).len(), 1, "un clic ne plie rien");
    assert_eq!(
        app.store.selected_annotation_ids.to_vec(),
        vec!["a"],
        "le relachement d'un clic sur un losange ne change pas la selection"
    );
}

/// **Un clic sur un losange n'est pas un re-clic** : on prend la flèche d'un clic tout près de
/// son milieu, puis, plus lentement qu'un double-clic, on clique sur son losange sans bouger. Rien ne
/// se plie (fiche 654), et la flèche **reste prise** : le cycle du clic (PICK-2) ne descend qu'au
/// relâchement d'un appui que l'arbitre a armé, et un appui pris par une poignée ne passe pas par
/// lui. C'était ma première hypothèse sur « le coude qu'on ne peut pas déplacer » ; elle était
/// fausse, et cette épreuve garde le scénario.
#[test]
fn test_fleche_un_clic_sur_un_losange_n_est_pas_un_reclic() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    const ECRAN: (f32, f32) = (1440.0, 900.0);
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.viewport.x = 300.0;
        b.viewport.y = 400.0;
    }
    app.store.add_annotation(
        &board,
        Annotation::membrane("m", -100.0, -150.0, 600.0, 300.0),
    );
    app.store
        .add_annotation(&board, Annotation::arrow("a", 0.0, 0.0, 400.0, 0.0));
    app.store.clear_selection();
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
    let clic = |app: &mut GlucoseApp, (x, y): (f64, f64)| {
        let (sx, sy) = app.store.viewport().vers_l_ecran((x, y));
        app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
        app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
        app.handle_mouse_up(MouseButton::Left);
    };
    clic(&mut app, (197.0, 0.0));
    assert_eq!(app.store.selected_annotation_ids.to_vec(), vec!["a"]);
    app.click_epoch -= std::time::Duration::from_millis(600);
    clic(&mut app, (200.0, 0.0));
    assert!(coudes(&app).is_empty(), "un clic ne plie rien");
    assert_eq!(
        app.store.selected_annotation_ids.to_vec(),
        vec!["a"],
        "la fleche doit rester prise"
    );
}

/// Un bout de flèche : son nœud, s'il en a un, et son point.
type UnBout = (Option<String>, (f64, f64));

/// Les deux bouts de la flèche « a ».
fn bouts(app: &GlucoseApp) -> (UnBout, UnBout) {
    match app
        .store
        .active_board()
        .and_then(|b| b.annotations.iter().find(|a| a.id() == "a").cloned())
    {
        Some(Annotation::Arrow {
            x,
            y,
            x2,
            y2,
            source_id,
            target_id,
            ..
        }) => ((source_id, (x, y)), (target_id, (x2, y2))),
        _ => panic!("la flèche « a »"),
    }
}

/// Un texte de 200 × 100 dont le coin haut gauche est en `(x, y)`.
fn texte(app: &mut GlucoseApp, id: &str, (x, y): (f64, f64)) {
    let board = app.store.project.active_board_id.clone();
    let mut t = Annotation::text(id, x, y, "nœud");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(200.0), Some(100.0));
    }
    app.store.add_annotation(&board, t);
    app.store.journal.clear();
    // Poser un nœud le choisit : la flèche, seule, reste celle qu'on tient.
    app.store.set_selected_annotation_ids(vec!["a".into()]);
    // L'index du rendu, où les poignées et l'accroche cherchent les nœuds.
    app.renderer.sync_spatial_index(&app.store);
}

/// **BOUT-1 — un bout glissé sur un nœud s'y branche**, et tout le geste se défait d'un seul
/// `Ctrl+Z`. Sa capture du 17/11 : *« aucun système permettant de bouger indépendamment les
/// points A et B d'une flèche »*.
#[test]
fn test_bout_1_un_bout_glisse_sur_un_noeud_s_y_branche() {
    let mut app = app_avec_fleche();
    texte(&mut app, "t", (600.0, -50.0));
    assert!(app.begin_arrow_bend(400.0, 0.0), "l'arrivée se prend");
    app.update_bend(500.0, 0.0);
    app.update_bend(700.0, 0.0);
    app.finish_bend();
    assert_eq!(
        bouts(&app).1 .0.as_deref(),
        Some("t"),
        "l'arrivée a rejoint le texte"
    );
    assert_eq!(bouts(&app).0 .0, None, "le départ n'a pas bougé");
    assert_eq!(bouts(&app).0 .1, (0.0, 0.0));
    app.store.undo();
    assert_eq!(bouts(&app).1, (None, (400.0, 0.0)), "un seul Ctrl+Z");
}

/// **BOUT-1 — lâché dans le vide, un bout se détache et reste où on l'a lâché** ; l'autre bout
/// garde son nœud.
#[test]
fn test_bout_1_lache_dans_le_vide_un_bout_reste_libre() {
    let mut app = app_avec_fleche();
    texte(&mut app, "s", (-300.0, -50.0));
    texte(&mut app, "c", (500.0, -50.0));
    let board = app.store.project.active_board_id.clone();
    app.store
        .rebrancher_la_fleche(&board, "a", Extremite::Depart, (Some("s"), (0.0, 0.0)));
    app.store
        .rebrancher_la_fleche(&board, "a", Extremite::Arrivee, (Some("c"), (400.0, 0.0)));
    app.store.journal.clear();
    // Le départ touche le bord droit du nœud « s » : c'est là qu'est sa poignée.
    let depart = {
        let board = app.store.active_board().expect("un tableau");
        let fleche = board.annotations.iter().find(|a| a.id() == "a").expect("a");
        arrow::path_in(fleche, board).expect("un tracé")[0]
    };
    assert!(
        app.begin_arrow_bend(depart.0, depart.1),
        "le départ se prend"
    );
    app.update_bend(150.0, 400.0);
    app.finish_bend();
    assert_eq!(
        bouts(&app).0,
        (None, (150.0, 400.0)),
        "libre, là où il est lâché"
    );
    assert_eq!(
        bouts(&app).1 .0.as_deref(),
        Some("c"),
        "l'arrivée garde son nœud"
    );
}

/// **BOUT-1 — un bout ne rejoint jamais le nœud de l'autre bout** : la flèche ne se referme
/// pas sur elle-même, comme celle qu'on trace (ARROW-2).
#[test]
fn test_bout_1_un_bout_ne_rejoint_pas_le_noeud_de_l_autre() {
    let mut app = app_avec_fleche();
    texte(&mut app, "s", (-300.0, -50.0));
    let board = app.store.project.active_board_id.clone();
    app.store
        .rebrancher_la_fleche(&board, "a", Extremite::Depart, (Some("s"), (0.0, 0.0)));
    app.store.journal.clear();
    assert!(app.begin_arrow_bend(400.0, 0.0));
    app.update_bend(-200.0, 0.0);
    app.finish_bend();
    assert_eq!(
        bouts(&app).1 .0,
        None,
        "l'arrivée reste libre au-dessus de sa source"
    );
}

/// **Redresser la flèche** retire tous ses coudes d'un geste, qu'un `Ctrl+Z` rend ; une flèche
/// sans coude ne se le voit pas proposer (APPLIQUE-1).
#[test]
fn test_redresser_la_fleche_retire_tous_ses_coudes_d_un_geste() {
    use crate::commandes::Commande;
    let mut app = app_avec_fleche();
    assert!(
        !app.s_applique(Commande::RedresserLaFleche),
        "rien à redresser"
    );
    let board = app.store.project.active_board_id.clone();
    app.store.insert_arrow_bend(&board, "a", 0, (100.0, 80.0));
    app.store.insert_arrow_bend(&board, "a", 1, (300.0, -80.0));
    app.store.journal.clear();
    assert_eq!(coudes(&app).len(), 2);
    assert!(app.s_applique(Commande::RedresserLaFleche));
    app.executer(Commande::RedresserLaFleche);
    assert!(coudes(&app).is_empty(), "tous ses coudes partent");
    app.store.undo();
    assert_eq!(coudes(&app).len(), 2, "un seul Ctrl+Z les rend");
}

/// **COUDE-1 — le clic droit sur un point orange propose « Retirer ce coude »**, et le clic sur
/// l'entrée le retire, d'un seul `Ctrl+Z`. Ailleurs qu'un coude, le menu ne le propose pas.
#[test]
fn test_coude_1_le_clic_droit_sur_un_coude_le_propose_et_le_retire() {
    use crate::ui::context_menu::{layout_context_menu, MenuAction, MenuRow};
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_avec_fleche();
    let board = app.store.project.active_board_id.clone();
    app.store.insert_arrow_bend(&board, "a", 0, (200.0, 80.0));
    app.store.journal.clear();
    let ecran = (1440.0_f32, 900.0_f32);
    let vp = app.store.viewport();
    let menu_sous = |app: &mut GlucoseApp, monde: (f64, f64)| {
        let (sx, sy) = vp.vers_l_ecran((monde.0, monde.1));
        app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
        app.handle_mouse_down(MouseButton::Right, ecran.0, ecran.1);
        app.handle_mouse_up(MouseButton::Right);
        let at = app.ui.context_menu_at.expect("le menu s'ouvre");
        let typo = &app.renderer.typography;
        layout_context_menu(&app.store, (typo, &app.ui), (at, None), ecran, 1.0, false)
            .expect("un menu")
    };
    let entree = |menu: &crate::ui::context_menu::ContextMenu| {
        menu.rows.iter().find_map(|r| match r {
            MenuRow::Item { action, rect, .. } if *action == MenuAction::RetirerLeCoude => {
                Some(*rect)
            }
            _ => None,
        })
    };

    let ailleurs = menu_sous(&mut app, (100.0, 0.0));
    assert!(
        entree(&ailleurs).is_none(),
        "loin d'un coude, rien à retirer"
    );
    app.ui.context_menu_at = None;

    let menu = menu_sous(&mut app, (200.0, 80.0));
    let (x, y, l, h) = entree(&menu).expect("« Retirer ce coude » est proposé");
    app.handle_cursor_moved(PhysicalPosition::new(
        f64::from(x + l / 2.0),
        f64::from(y + h / 2.0),
    ));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_mouse_up(MouseButton::Left);
    assert!(coudes(&app).is_empty(), "le coude est retiré");
    app.store.undo();
    assert_eq!(coudes(&app), vec![(200.0, 80.0)], "un seul Ctrl+Z le rend");
}

/// **Un double-clic au milieu d'une flèche écrit dessus** : c'est là que son texte se lit. Le losange du milieu prenait
/// l'appui et ajoutait un coude. Un coude ne naît qu'au premier mouvement, comme une étape de détour se fige.
#[test]
fn fleche_651_un_double_clic_au_milieu_ecrit() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    const ECRAN: (f32, f32) = (1440.0, 900.0);
    for deja_choisie in [false, true] {
        let mut app = GlucoseApp::new();
        let board = app.store.project.active_board_id.clone();
        if let Some(b) = app.store.active_board_mut() {
            b.annotations.clear();
            b.viewport.x = 300.0;
            b.viewport.y = 400.0;
        }
        app.store
            .add_annotation(&board, Annotation::arrow("a", 0.0, 0.0, 400.0, 0.0));
        if !deja_choisie {
            app.store.clear_selection();
        }
        app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
        for _ in 0..2 {
            let (x, y) = app.store.viewport().vers_l_ecran((200.0, 0.0));
            app.handle_cursor_moved(PhysicalPosition::new(x, y));
            app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
            app.handle_mouse_up(MouseButton::Left);
        }
        assert!(app.editing_session.is_some(), "on écrit ({deja_choisie})");
        assert!(coudes(&app).is_empty(), "aucun coude ({deja_choisie})");
    }
}
