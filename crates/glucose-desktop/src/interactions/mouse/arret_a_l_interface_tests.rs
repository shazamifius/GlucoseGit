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
