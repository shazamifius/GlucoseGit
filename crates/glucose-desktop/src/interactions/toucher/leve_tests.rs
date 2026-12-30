//! **Un doigt levé n'est plus nulle part** (🐞 446) : rien ne reste éclairé là où il s'est levé, et une souris éclaire toujours.

use super::*;
use crate::dock::TabId;
use crate::ui::question::{Question, Reponse, Suite};
use glucose_core::types::Annotation;

const ECRAN: (u32, u32) = (1280, 720);

/// Ce qui met un écran en place.
type Scene = fn(&mut GlucoseApp);

/// Ce qui peut s'éclairer sous une main, et de quoi l'ouvrir.
const SCENES: [(&str, Scene); 5] = [
    ("la barre", |_| {}),
    ("un panneau", |app| {
        app.dock_manager.toggle_tab(TabId::Organize);
    }),
    ("le menu", |app| {
        app.ui.context_menu_at = Some((300.0, 200.0))
    }),
    ("une question", |app| {
        let question = Question {
            titre: "Lequel ?".into(),
            choix: vec![
                ("L'un".into(), Reponse::Oui),
                ("L'autre".into(), Reponse::Non),
            ],
            ..Default::default()
        };
        app.demander(question, Suite::NouveauDocument);
    }),
    ("la palette", |app| {
        app.ouvrir_la_palette(crate::commandes::palette::But::Lancer)
    }),
];

fn scene(ouvrir: fn(&mut GlucoseApp)) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.current_toast = None;
    ouvrir(&mut app);
    app
}

fn image(app: &mut GlucoseApp) -> Vec<u8> {
    app.ui.current_toast = None;
    app.une_image_sans_fenetre(ECRAN);
    app.pixmap.as_ref().expect("une image").data().to_vec()
}

fn souris(app: &mut GlucoseApp, (x, y): (f64, f64)) {
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(x, y));
}

/// Tous les points d'une grille de l'écran.
fn points() -> impl Iterator<Item = (f64, f64)> {
    (0..18).flat_map(|j| {
        (0..16).map(move |i| (40.0 + 80.0 * f64::from(i), 20.0 + 40.0 * f64::from(j)))
    })
}

/// **Où qu'une main soit passée, l'image sans main est celle d'une souris loin de l'écran** ; là où une souris éclaire,
/// elle éclaire encore en revenant.
#[test]
fn leve_446_rien_ne_reste_eclaire_ou_la_main_etait() {
    for (nom, ouvrir) in SCENES {
        let mut app = scene(ouvrir);
        souris(&mut app, (-9000.0, -9000.0));
        let nue = image(&mut app);
        let mut eclaires = 0;
        for ici in points() {
            souris(&mut app, ici);
            if image(&mut app) == nue {
                continue;
            }
            eclaires += 1;
            app.la_main_est_partie();
            assert!(image(&mut app) == nue, "{nom}, en {ici:?}");
            souris(&mut app, ici);
            assert!(
                image(&mut app) != nue,
                "{nom} : la souris éclaire, en {ici:?}"
            );
            if eclaires == 4 {
                break;
            }
        }
        assert!(
            eclaires > 0,
            "{nom} : une souris doit éclairer quelque chose"
        );
    }
}

/// **Le défaut, joué** : le doigt se pose à côté, glisse sur une réponse, s'y lève ; il n'a rien choisi, rien ne reste éclairé.
#[test]
fn leve_446_un_doigt_leve_sur_une_rangee_ne_l_eclaire_plus() {
    let (_, ouvrir) = SCENES[3];
    let mut app = scene(ouvrir);
    souris(&mut app, (-9000.0, -9000.0));
    let nue = image(&mut app);
    let allumee = |app: &mut GlucoseApp, ici| {
        souris(app, ici);
        image(app) != nue
    };
    let rangee = points()
        .find(|p| allumee(&mut app, *p))
        .expect("une rangée s'éclaire");
    for fin in [TouchPhase::Ended, TouchPhase::Cancelled] {
        app.un_doigt(1, TouchPhase::Started, (5.0, 5.0));
        app.un_doigt(1, TouchPhase::Moved, rangee);
        assert!(image(&mut app) != nue, "sous le doigt, elle s'éclaire");
        app.un_doigt(1, fin, rangee);
        assert!(app.ui.question.is_some(), "rien n'est répondu");
        assert!(image(&mut app) == nue, "{fin:?}");
    }
}

/// Tant qu'un autre doigt tient l'écran, la main est encore là.
#[test]
fn leve_446_le_dernier_doigt_seul_emporte_la_main() {
    let mut app = scene(|_| {});
    app.un_doigt(1, TouchPhase::Started, (500.0, 400.0));
    app.un_doigt(2, TouchPhase::Started, (700.0, 400.0));
    app.un_doigt(1, TouchPhase::Ended, (500.0, 400.0));
    assert!(!app.curseur.leve);
    app.un_doigt(2, TouchPhase::Ended, (700.0, 400.0));
    assert!(app.curseur.leve);
}

/// Un nœud touché ne reste pas survolé, et la souris n'est plus dans le monde ; une souris qui bouge y revient.
#[test]
fn leve_446_le_noeud_touche_n_est_plus_survole() {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        Annotation::text("n", 0.0, 0.0, "un texte assez long"),
    );
    image(&mut app);
    let (x, y) = app.store.viewport().vers_l_ecran((0.0, 0.0));
    let ici = (x + 20.0, y + 10.0);
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(ici.0, ici.1));
    assert_eq!(
        app.ui.noeud_survole.as_deref(),
        Some("n"),
        "une souris le survole"
    );
    app.un_doigt(1, TouchPhase::Started, ici);
    app.un_doigt(1, TouchPhase::Ended, ici);
    assert_eq!(app.ui.noeud_survole, None);
    assert_eq!(app.souris_dans_le_monde(), None);
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(ici.0, ici.1));
    assert_eq!(app.ui.noeud_survole.as_deref(), Some("n"));
    assert!(app.souris_dans_le_monde().is_some());
}

/// Le fantôme de l'outil armé ne reste pas où le doigt s'est levé.
#[test]
fn leve_446_le_fantome_d_un_outil_part_avec_le_doigt() {
    let mut app = scene(|app| app.ui.active_tool = crate::ui::ActiveTool::Text);
    image(&mut app);
    souris(&mut app, (640.0, 400.0));
    assert!(app.ui.placement.fantome.is_some(), "la souris le montre");
    app.la_main_est_partie();
    assert_eq!(app.ui.placement.fantome, None);
}

/// Une souris qui revient sur le bouton que le doigt vient de quitter l'éclaire de nouveau : l'écran le demande.
#[test]
fn leve_446_la_souris_revenue_sur_le_meme_bouton_l_eclaire() {
    let mut app = scene(|_| {});
    let sur_un_bouton = |p: &(f64, f64)| {
        souris(&mut app, *p);
        app.ui.survol.bouton().is_some()
    };
    let ici = points().find(sur_un_bouton).expect("un bouton de la barre");
    image(&mut app);
    app.la_main_est_partie();
    image(&mut app);
    app.sonde_demandee.take();
    souris(&mut app, ici);
    assert!(app.sonde_demandee.take(), "rien ne redessine la barre");
}
