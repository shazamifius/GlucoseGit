//! **Un toucher pris par l'interface n'arrive jamais au canevas** (🐞 364) : la languette de la barre laissait passer le sien, et
//! il choisissait le nœud dessous. Ici, un nœud remplit tout l'écran, et chaque point de chaque morceau se touche.

use crate::app::GlucoseApp;
use crate::typography::Typography;
use crate::ui::rail::{layout_rail, Boite};
use glucose_core::types::{Annotation, Viewport};
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

/// Un téléphone debout, interface à 200 %, puis une fenêtre de bureau.
const ECRANS: [((f32, f32), f32); 2] = [((720.0, 1600.0), 2.0), ((1440.0, 900.0), 1.0)];

/// Un seul nœud, bien plus grand que l'écran, sous toute l'interface.
fn couvert((largeur, _): (f32, f32), echelle: f32) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
        b.folders.clear();
    }
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    let mut fond = Annotation::text("fond", -2000.0, -2000.0, "dessous");
    if let Annotation::Text { width, height, .. } = &mut fond {
        (*width, *height) = (Some(6000.0), Some(6000.0));
    }
    app.store.add_annotation(&board, fond);
    // Posé, il est choisi : on part de rien.
    app.store.clear_selection();
    app.ui.scale_factor = echelle;
    crate::ui::rail::decider(&mut app.ui, &Typography::new(), &app.store, largeur);
    app
}

/// Neuf points de cette boîte : ses coins, à un pixel du bord, ses milieux et son centre.
fn points((x, y, l, h): Boite) -> Vec<(f32, f32)> {
    let places = |d: f32, t: f32| [d + 1.0, d + t / 2.0, d + t - 1.0];
    (places(x, l).into_iter())
        .flat_map(|px| places(y, h).map(|py| (px, py)))
        .collect()
}

fn toucher(app: &mut GlucoseApp, (x, y): (f32, f32), (l, h): (f32, f32)) {
    app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), f64::from(y)));
    app.handle_mouse_down(MouseButton::Left, l, h);
    app.handle_mouse_up(MouseButton::Left);
}

/// Touche chaque point du morceau, chaque fois dans un Glucose neuf, préparé ainsi.
fn s_arrete_la(quoi: &str, morceau: impl Fn(&mut GlucoseApp, (f32, f32)) -> Option<Boite>) {
    let mut touches = 0;
    for (ecran, echelle) in ECRANS {
        let Some(boite) = morceau(&mut couvert(ecran, echelle), ecran) else {
            continue;
        };
        for p in points(boite) {
            let mut app = couvert(ecran, echelle);
            morceau(&mut app, ecran);
            // « Images » est peut-être sous ce point : son sélecteur se referme sans rien choisir.
            crate::dialogue::epreuve::choisir(None);
            toucher(&mut app, p, ecran);
            assert!(
                app.store.compte_de_la_selection() == 0 && app.editing_session.is_none(),
                "{quoi} touché en {p:?} sur {ecran:?} : le canevas l'a reçu"
            );
            touches += 1;
        }
    }
    assert!(touches > 0, "{quoi} ne s'est montré sur aucun écran");
}

/// L'épreuve voit bien un toucher qui passe : au milieu du canevas, le nœud se choisit.
#[test]
fn interface_364_le_canevas_recoit_ce_qui_ne_touche_pas_l_interface() {
    for (ecran, echelle) in ECRANS {
        let mut app = couvert(ecran, echelle);
        assert_eq!(app.store.compte_de_la_selection(), 0);
        toucher(&mut app, (ecran.0 / 2.0, ecran.1 / 2.0), ecran);
        assert!(app.store.compte_de_la_selection() > 0, "sur {ecran:?}");
    }
}

#[test]
fn interface_364_la_bande_du_haut() {
    s_arrete_la("la bande", |app, (l, _)| {
        Some((0.0, 0.0, l, app.ui.header_height()))
    });
}

#[test]
fn interface_364_la_languette() {
    s_arrete_la("la languette", |app, ecran| {
        let typo = Typography::new();
        (app.ui.rail.actif).then(|| layout_rail(&app.ui, &typo, ecran).languette)
    });
}

#[test]
fn interface_364_la_barre_depliee() {
    s_arrete_la("la barre dépliée", |app, ecran| {
        app.ui.rail.ouvert = app.ui.rail.actif;
        layout_rail(&app.ui, &Typography::new(), ecran).panneau
    });
}

#[test]
fn interface_364_la_minicarte() {
    s_arrete_la("la minicarte", |app, (l, h)| {
        let (s, visible) = (app.ui.scale(), app.ui.ecran_visible((l, h)));
        crate::ui::minimap::layout_minimap(&app.store, l, h, s, visible)
            .map(|m| (m.mm_x, m.mm_y, m.mm_w, m.mm_h))
    });
}

/// Un message, celui qui passe comme celui qu'on lit : le toucher le ferme, et s'arrête là.
#[test]
fn interface_364_un_message() {
    for a_lire in [false, true] {
        s_arrete_la("un message", |app, ecran| {
            match a_lire {
                true => app.ui.show_toast_a_lire("Un message qui reste"),
                false => app.ui.show_toast("Un message qui passe"),
            }
            // Une image l'a montré.
            app.ui.current_toast.as_ref()?.montrer();
            app.ui
                .pose_du_message(ecran, &app.store, &Typography::new())
                .map(|p| p.pilule)
        });
    }
}

/// Une question couvre tout l'écran : aucun point du canevas ne répond derrière elle.
#[test]
fn interface_364_une_question() {
    s_arrete_la("une question", |app, (l, h)| {
        app.montrer_les_reglages();
        app.ui.question.is_some().then_some((0.0, 0.0, l, h))
    });
}

/// **Un tiroir passe devant la minicarte** (🐞 444) : la rangée qu'on voit au-dessus d'elle prend le clic. Il allait à la minicarte, cachée
/// dessous : la vue partait, et la dernière rangée d'une liste ne répondait pas.
#[test]
fn bug_444_un_tiroir_passe_devant_la_minicarte() {
    use crate::dock::domains::layout_domains_panel;
    use crate::dock::TabId;
    let mut app = GlucoseApp::new();
    app.dock_manager.droite = vec![TabId::Domains];
    for k in 0..40 {
        let habit = ("#123456".into(), "AUT".into());
        (app.store.creer_un_domaine(&format!("D{k}"), habit, k)).expect("créé");
    }
    let (l, h) = app.taille_de_la_fenetre();
    let ecran = app.screen_frame(l, h);
    let cadre = crate::dock::cadre_du_panneau(&app.dock_manager, &app.store, ecran, TabId::Domains);
    let panneau = layout_domains_panel(
        cadre.expect("ouvert"),
        &app.store,
        &app.dock_manager.domains,
    );
    let voir = panneau.rows.last().expect("des rangées").voir;
    let (x, y) = (voir.x + voir.w / 2.0, voir.y + voir.h / 2.0);
    let (s, visible) = (app.ui.scale(), app.ui.ecran_visible((l, h)));
    let dessous = crate::ui::point_minimap(&app.store, x, y, (l, h), (s, visible));
    assert!(dessous.is_some(), "aveugle : la minicarte est ailleurs");
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(x.into(), y.into()));
    app.handle_mouse_down(MouseButton::Left, l, h);
    app.handle_mouse_up(MouseButton::Left);
    assert!(app.store.domaine_regarde.is_some(), "la rangée répond");
    let vue = app.store.viewport();
    app.handle_mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -3.0));
    assert!(app.dock_manager.domains.decalage > 0, "la molette aussi");
    assert_eq!(app.store.viewport(), vue);
    assert!(
        !app.minimap_tenue && !app.animator.is_running(),
        "la vue reste"
    );
}

/// **Le premier nom du chemin se touche au téléphone** : c'est lui qu'on touche, là où il se lit, et la languette garde sa place.
#[test]
fn fil_735_toucher_le_premier_nom_remonte() {
    let (ecran, echelle) = ECRANS[0];
    let mut app = couvert(ecran, echelle);
    let racine = app.store.project.active_board_id.clone();
    let dossier = glucose_core::types::CanvasFolder::new("d", "Recherches", String::new());
    app.store.create_folder(&racine, dossier);
    app.store.try_enter_folder("d").expect("y entrer");
    let languette = layout_rail(&app.ui, &Typography::new(), ecran).languette;
    let fil = crate::ui::breadcrumb::layout_breadcrumb(
        &app.store,
        &app.renderer.typography,
        crate::ui::breadcrumb::coin(&app.ui),
        app.ui.scale_factor,
    );
    let (x, y, _, h) = fil[0].rect;
    let bord = languette.0 + languette.2;
    assert!(x >= bord, "{x} : sous la languette, qui finit à {bord}");
    toucher(&mut app, (bord - 1.0, y + h / 2.0), ecran);
    assert_ne!(app.store.project.active_board_id, racine, "pas encore");
    app.ui.rail.ouvert = false;
    toucher(&mut app, (x + 1.0, y + h / 2.0), ecran);
    assert_eq!(app.store.project.active_board_id, racine, "remonté");
}
