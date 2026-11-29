//! **Les champs sous les cases, à la vraie main** (fiche 209) : « Sous la case » dans le panneau
//! montre un champ sous chaque case, et un double clic sur sa rangée l'écrit.

use crate::app::GlucoseApp;
use crate::dock::storyboard::layout_storyboard_panel;
use crate::dock::{cadre_du_panneau, TabId, WidgetRect};
use crate::ui::question::Suite;
use glucose_core::store::storyboard::{Grille, Texte, DESCRIPTION};
use glucose_core::types::{StoryboardPanel, Viewport};
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

const ECRAN: (f32, f32) = (1440.0, 900.0);

/// Un tableau vu à l'échelle 1, un storyboard de huit cases, le panneau ouvert et peint.
fn app() -> (GlucoseApp, String, String) {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    let board = app.store.project.active_board_id.clone();
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    let grille = Grille {
        largeur: 160.0,
        ..Grille::default()
    };
    let sb = app
        .store
        .poser_le_storyboard(&board, grille, (400.0, 100.0))
        .expect("posé");
    app.store.clear_selection();
    app.dock_manager.toggle_tab(TabId::Storyboard);
    peindre(&mut app);
    (app, board, sb)
}

fn peindre(app: &mut GlucoseApp) {
    app.une_image_sans_fenetre((ECRAN.0 as u32, ECRAN.1 as u32));
}

/// Un clic au point de l'écran, puis une image peinte.
fn cliquer(app: &mut GlucoseApp, (x, y): (f64, f64)) {
    app.handle_cursor_moved(PhysicalPosition::new(x, y));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_mouse_up(MouseButton::Left);
    peindre(app);
}

fn centre(r: WidgetRect) -> (f64, f64) {
    (f64::from(r.x + r.w / 2.0), f64::from(r.y + r.h / 2.0))
}

/// Un point de la rangée `k` de la bande de cette case — 0 : la description.
fn dans_la_rangee(c: &StoryboardPanel, k: usize) -> (f64, f64) {
    let haut = c.y + c.height + DESCRIPTION * k as f64;
    (c.x + c.width - 30.0, haut + DESCRIPTION / 2.0)
}

/// Le bouton « Sous la case » du champ de ce rang, dans le panneau.
fn sous_la_case(app: &GlucoseApp, champ: usize) -> WidgetRect {
    let ecran = app.screen_frame(ECRAN.0, ECRAN.1);
    let cadre =
        cadre_du_panneau(&app.dock_manager, &app.store, ecran, TabId::Storyboard).expect("ouvert");
    let s = &app.dock_manager.storyboard;
    let layout = layout_storyboard_panel(cadre, s, &s.contenu);
    let case = layout
        .lecture
        .and_then(|l| l.case)
        .expect("une case choisie");
    let rangee = case.textes.iter().find(|r| r.texte == Texte::Champ(champ));
    rangee.and_then(|r| r.sous).expect("son bouton")
}

/// **« Sous la case » montre le champ sous chaque case, et le cache** (fiche 209) : par le
/// panneau, à la vraie souris ; la deuxième rangée de cases descend d'une rangée de bande, et
/// remonte au second clic.
#[test]
fn champs_209_sous_la_case_montre_le_champ_puis_le_cache() {
    let (mut app, board, sb) = app();
    let case = app.store.cases(&board, &sb)[0].clone();
    cliquer(&mut app, dans_la_rangee(&case, 0));
    assert_eq!(app.ui.storyboard.choisie.as_deref(), Some(case.id.as_str()));
    let y = |app: &GlucoseApp| app.store.cases(&board, &sb)[4].y;
    let depart = y(&app);
    let montre = |app: &GlucoseApp| {
        let s = app.store.storyboard(&board, &sb).expect("posé");
        s.champs
            .iter()
            .map(|c| c.sous_les_cases)
            .collect::<Vec<_>>()
    };
    let bouton = centre(sous_la_case(&app, 2));
    cliquer(&mut app, bouton);
    assert_eq!(montre(&app), [false, false, true], "les Notes, seules");
    assert_eq!(y(&app), depart + DESCRIPTION, "la deuxième rangée descend");
    let bouton = centre(sous_la_case(&app, 2));
    cliquer(&mut app, bouton);
    assert_eq!(montre(&app), [false, false, false], "cachées de nouveau");
    assert_eq!(y(&app), depart);
}

/// **Un double clic sur la rangée d'un champ l'écrit** (fiche 209) — celle de la description
/// écrit la description : la même loi dit au dessin et au clic quelle rangée est où.
#[test]
fn champs_209_un_double_clic_sur_sa_rangee_ecrit_le_champ() {
    let (mut app, board, sb) = app();
    for champ in [0, 2] {
        let montrer = glucose_core::types::Reglage::SousLesCases {
            champ,
            montre: true,
        };
        app.store.regler_le_storyboard((&board, &sb), montrer);
    }
    let case = app.store.cases(&board, &sb)[1].clone();
    let ecrit = |app: &mut GlucoseApp, k: usize| {
        app.ui.question = None;
        for _ in 0..2 {
            cliquer(app, dans_la_rangee(&case, k));
        }
        match &app.ui.question {
            Some((
                _,
                Suite::EcrireLaCase {
                    case: id, texte, ..
                },
            )) if *id == case.id => *texte,
            _ => panic!("la rangée {k} ne demande rien"),
        }
    };
    assert_eq!(ecrit(&mut app, 0), Texte::Description);
    assert_eq!(ecrit(&mut app, 1), Texte::Champ(0), "le Dialogue");
    assert_eq!(
        ecrit(&mut app, 2),
        Texte::Champ(2),
        "les Notes, l'Action cachée"
    );
}

/// **Le fantôme a la bande du storyboard** (fiche 209) : la grille armée pour le ranger, et la
/// place où tomberait une case tenue, comptent ses champs montrés.
#[test]
fn champs_209_le_fantome_a_la_bande_du_storyboard() {
    let (mut app, board, sb) = app();
    let montrer = glucose_core::types::Reglage::SousLesCases {
        champ: 1,
        montre: true,
    };
    app.store.regler_le_storyboard((&board, &sb), montrer);
    let case = app.store.cases(&board, &sb)[0].clone();
    let hauteur = case.height + 2.0 * DESCRIPTION;
    let grille = app.store.grille_du_storyboard(&board, &sb).expect("posé");
    app.ui.placement.storyboard = Some(grille);
    app.ui.placement.cible = Some(sb.clone());
    app.mouse_pos = (300.0, 300.0);
    let armee = app.fantome_du_storyboard();
    assert_eq!(armee.len(), 8);
    assert_eq!(armee[0].height, hauteur, "la grille armée");
    app.ui.placement.storyboard = None;
    app.ui.placement.cible = None;

    let depart = dans_la_rangee(&case, 0);
    app.handle_cursor_moved(PhysicalPosition::new(depart.0, depart.1));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_cursor_moved(PhysicalPosition::new(depart.0 + 30.0, depart.1 + 10.0));
    let tenue = app.fantome_du_storyboard();
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(tenue.len(), 1, "la place de la case tenue");
    assert_eq!(tenue[0].height, hauteur);
}
