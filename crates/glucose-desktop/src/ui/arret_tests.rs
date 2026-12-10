//! L'avertissement de Mary, à l'écran (fiche 314).

use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, BoardImage, MembraneMode, Viewport};

/// Une étirée « E » arrêtée par la photo verrouillée « mur » : son texte tiré à x = 700, le mur
/// en x = 400. La vue à l'échelle 1, à l'origine.
fn app_arretee() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    let mut e = Annotation::membrane("E", 0.0, 100.0, 200.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut e {
        *mode = MembraneMode::Stretched;
    }
    let mut t = Annotation::text("dedans", 20.0, 120.0, "t");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(100.0), Some(40.0));
    }
    t.set_membrane_id(Some("E".into()));
    let mut mur = BoardImage::new("mur", 450.0, 150.0, 100.0, 100.0);
    mur.locked = true;
    // Par les gestes du Store : le document écrit (le pilote) ne connaît que ce que le journal a vu.
    app.store.remove_annotations(&b, &["welcome-card"]);
    app.store.add_annotation(&b, e);
    app.store.add_annotation(&b, t);
    app.store.add_image(&b, mur);
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&b, vue);
    app.store.begin_live_edit();
    app.store
        .set_annotation_rect(&b, "dedans", Rect::new(600.0, 120.0, 100.0, 40.0));
    app.store
        .etirer_autour(&b, &["dedans".to_string()], &mut Vec::new());
    app.store.end_live_edit();
    app.store.clear_selection();
    // Le message de bienvenue ouvrirait le calque à lui seul : la garde de l'avertissement serait
    // aveugle (le 5e sabotage d'`arret-ecran.json`).
    app.ui.current_toast = None;
    super::tenir(&app.store, &mut app.ui);
    app
}

/// **L'étiquette se pose sous l'étirée, l'anneau autour du mur, et un clic vole jusqu'à lui** —
/// par le vrai chemin de la souris.
#[test]
fn arret_ecran_1_l_etiquette_vole_jusqu_au_mur() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_arretee();
    let poses = super::placer(&app.store, &app.ui, &app.renderer.typography);
    assert_eq!(poses.len(), 1, "une étirée arrêtée, un avertissement");
    // Le calque qui le dessine ne se peint que si l'interface attend une décision (DECISION-1).
    assert!(app.ui.attend_une_decision(&app.store), "le calque se peint");
    let a = &poses[0];
    assert_eq!(a.mur, "mur");
    let (ax, ay, al, ah) = a.anneaux[0];
    assert!(
        ax < 400.0 && ay < 100.0 && ax + al > 500.0 && ay + ah > 200.0,
        "l'anneau entoure le mur"
    );
    let (x, y, l, h) = a.etiquette;
    assert!(y >= 300.0, "sous l'étirée : {:?}", a.etiquette);
    let (lw, hw) = app.taille_de_la_fenetre();
    app.handle_cursor_moved(PhysicalPosition::new(
        f64::from(x + l / 2.0),
        f64::from(y + h / 2.0),
    ));
    app.handle_mouse_down(MouseButton::Left, lw, hw);
    app.handle_mouse_up(MouseButton::Left);
    let cible = app.vol.cible().expect("le clic a fait voler la vue");
    let bandeau = f64::from(app.ui.header_height());
    let centre = (
        (f64::from(lw) / 2.0 - cible.x) / cible.scale,
        (bandeau + (f64::from(hw) - bandeau) / 2.0 - cible.y) / cible.scale,
    );
    assert!(
        (centre.0 - 450.0).abs() < 2.0 && (centre.1 - 150.0).abs() < 2.0,
        "la vue vise le mur : {centre:?}"
    );
}

/// **Libérée, l'avertissement tombe** : le mur déverrouillé, l'étirée finit de grandir et plus rien
/// ne se pose.
#[test]
fn arret_ecran_2_liberee_l_avertissement_tombe() {
    let mut app = app_arretee();
    let b = app.store.project.active_board_id.clone();
    app.store.select_image("mur".to_string(), false);
    assert_eq!(app.store.toggle_lock_selection(&b), Some(false));
    super::tenir(&app.store, &mut app.ui);
    assert!(super::placer(&app.store, &app.ui, &app.renderer.typography).is_empty());
}

/// **Le document du pilote** (fiche 314) : non gardé, il écrit l'étirée arrêtée dans le fichier
/// `GLUCOSE_ARRET_SORTIE` ; `GLUCOSE_ARRET_SORTIE=/chemin cargo test … fabrique_l_etiree_arretee --
/// --ignored`.
#[test]
#[ignore = "fabrique un document pour le pilote"]
fn fabrique_l_etiree_arretee() {
    let Some(sortie) = std::env::var_os("GLUCOSE_ARRET_SORTIE") else {
        return;
    };
    let mut app = app_arretee();
    app.consigner();
    app.save_to(std::path::PathBuf::from(sortie));
}

/// **Au jaune d'emphase, jamais en fond** (`docs/style.md`, le chef, 10/12 19 h 44) : l'anneau et le
/// bord de l'étiquette prennent le jeton `accent_primary` du thème ; le fond de l'étiquette, non.
#[test]
fn arret_ecran_3_la_couleur_est_le_jeton_de_l_accent() {
    let app = app_arretee();
    let theme = crate::theme::Theme::default();
    let typo = &app.renderer.typography;
    let (lw, hw) = app.taille_de_la_fenetre();
    let mut pixmap = tiny_skia::Pixmap::new(lw as u32, hw as u32).expect("pixmap");
    super::dessiner(&mut pixmap.as_mut(), &app.store, &app.ui, (typo, &theme));
    let poses = super::placer(&app.store, &app.ui, typo);
    let couleur = |x: f32, y: f32| {
        let p = pixmap.pixel(x as u32, y as u32).expect("dans l'image");
        (p.red(), p.green(), p.blue())
    };
    let jeton = theme.accent_primary.to_color_u8();
    let jaune = (jeton.red(), jeton.green(), jeton.blue());
    let (ax, ay, al, _) = poses[0].anneaux[0];
    assert_eq!(couleur(ax + al / 2.0, ay), jaune, "l'anneau");
    let (x, y, l, h) = poses[0].etiquette;
    // Le bord est posé sur la grille : son pixel est celui où tombe le bord arrondi.
    assert_eq!(
        couleur(x + l / 2.0, y + 0.5),
        jaune,
        "le bord de l'étiquette"
    );
    assert_ne!(couleur(x + 3.0, y + h / 2.0), jaune, "jamais en fond");
}
