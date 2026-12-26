//! Le contenu des membranes minimisées, à leur échelle (fiche 278, tranche 3), par la voie
//! processeur.

use crate::params::{Pointer, SceneOverlay};
use crate::renderer::{Cadrage, Regard, Renderer};
use crate::ui::UiState;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, MembraneMode, Viewport};
use tiny_skia::Pixmap;

const ECRAN: (u32, u32) = (1440, 900);
/// La marge de la membrane : une minimisée recule d'une marge et en compte deux de plus que sa
/// place utile ; son point fixe (le coin intérieur) tombe sur l'ancien coin.
const P: f64 = glucose_core::membrane_space::MARGE_DE_MEMBRANE;

/// Une minimisée de 200 × 200 en (100, 200), qui porte une membrane rouge de 800 × 800 à son
/// coin : `k` = 1/4, la rouge la remplit exactement.
fn document(mode: MembraneMode) -> Store {
    let mut store = Store::new("Projet");
    let board = store.project.active_board_id.clone();
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    store.set_viewport(&board, vue);
    let mut m = Annotation::membrane("m", 100.0 - P, 200.0 - P, 200.0 + 2.0 * P, 200.0 + 2.0 * P);
    if let Annotation::Membrane { mode: le_sien, .. } = &mut m {
        *le_sien = mode;
    }
    let mut rouge = Annotation::membrane("rouge", 100.0, 200.0, 800.0, 800.0);
    if let Annotation::Membrane { color, .. } = &mut rouge {
        *color = Some("#ff0000".into());
    }
    rouge.set_membrane_id(Some("m".into()));
    store.add_annotation(&board, m);
    store.add_annotation(&board, rouge);
    store.clear_selection();
    store
}

fn rendre(store: &Store) -> Pixmap {
    let mut image = Pixmap::new(ECRAN.0, ECRAN.1).expect("une image");
    let guides = glucose_core::smart_align::SnapGuides::default();
    Renderer::new().render(
        &mut image.as_mut(),
        store,
        &mut UiState::new(),
        SceneOverlay::sans_rien(&guides),
        Pointer { x: -1.0, y: -1.0 },
        Regard::immobile(),
    );
    image
}

/// Combien ce pixel penche vers le rouge.
fn rougeur(image: &Pixmap, (x, y): (u32, u32)) -> i32 {
    let p = image.pixel(x, y).expect("dans l'image");
    i32::from(p.red()) - i32::from(p.green())
}

/// **Le cadrage donne au contenu d'une minimisée sa propre vue** : la scène ne le porte plus, la
/// sous-vue le porte, à l'échelle composée, son coin sur celui de la membrane.
#[test]
fn mode_3_le_cadrage_prete_sa_vue_a_la_minimisee() {
    let store = document(MembraneMode::Minimized);
    let mut renderer = Renderer::new();
    let (_, rangs, _) = renderer.cadrer(&store, ECRAN, 0.0, Cadrage::plein());
    // Rang 0 : m ; rang 1 : la rouge.
    assert_eq!(rangs, [0], "la scène ne porte que la minimisée");
    let sv = &renderer.reduites.sous_vues;
    assert_eq!(sv.len(), 1);
    assert_eq!(sv[0].rangs, [1]);
    assert!((sv[0].vp.scale - 0.25).abs() < 1e-12);
    // Ses flèches lisent leurs bouts depuis son contenu, pas depuis le monde.
    let scene = crate::params::ViewPass {
        board: store.active_board(),
        vp: sv[0].vp,
        visibles: &[],
        vues: &[],
        index: &renderer.spatial_hash,
        contournement: Some(renderer.contournement()),
        header_h: 0.0,
        densite: 1.0,
    };
    let bouts = super::passe_de(scene, &sv[0])
        .contournement
        .and_then(|c| c.bouts);
    assert_eq!(bouts.map(|b| b.cadre), Some(Some(0)));
    let coin = (sv[0].vp).vers_l_ecran((100.0, 200.0));
    assert_eq!(
        coin,
        (100.0, 200.0),
        "le coin du contenu tombe sur celui de la membrane"
    );
}

/// **À l'écran : la rouge tient dans la membrane, et rien n'est resté à sa place vraie.**
/// Classique, la même rouge déborde jusqu'en (900, 1000) ; minimisée, elle remplit la boîte et
/// le dehors reste nu.
#[test]
fn mode_3_le_contenu_d_une_minimisee_tient_dans_sa_boite() {
    let classique = rendre(&document(MembraneMode::Classic));
    let minimisee = rendre(&document(MembraneMode::Minimized));
    let dedans = (200, 300);
    let dehors = (600, 700);
    assert!(
        rougeur(&classique, dehors) > 10,
        "classique, la rouge déborde"
    );
    assert!(
        rougeur(&minimisee, dedans) > 10,
        "minimisée, elle est dans la boîte"
    );
    assert!(
        rougeur(&minimisee, dehors).abs() <= 2,
        "minimisée, le dehors est nu : {}",
        rougeur(&minimisee, dehors)
    );
}

/// La minimisée du clic : 200 × 200 utiles (plus sa marge) en (100, 200), son contenu « grande »
/// jusqu'en (900, 1000) — k = 1/4. La petite, dans la grande, en (500, 600) vraie, se voit en
/// (200, 300), 50 × 50. La marge écarte la grande du bord : là où on lâche, c'est elle qu'on voit.
fn app_minimisee() -> crate::app::GlucoseApp {
    let mut app = crate::app::GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    let mut m = Annotation::membrane("m", 100.0 - P, 200.0 - P, 200.0 + 2.0 * P, 200.0 + 2.0 * P);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    let mut grande = Annotation::membrane("grande", 100.0, 200.0, 800.0, 800.0);
    grande.set_membrane_id(Some("m".into()));
    let mut petite = Annotation::membrane("petite", 500.0, 600.0, 200.0, 200.0);
    petite.set_membrane_id(Some("grande".into()));
    for a in [m, grande, petite] {
        app.store.add_annotation(&board, a);
    }
    app
}

/// **Le clic vise ce qu'il voit** : dans la minimisée, une petite membrane de son contenu
/// s'attrape là où elle est dessinée — et plus du tout à sa place vraie, où rien ne se voit.
#[test]
fn mode_3_le_clic_vise_le_contenu_la_ou_il_est_dessine() {
    let mut app = app_minimisee();
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let vise = |app: &crate::app::GlucoseApp, x, y| app.pick_candidate_at(x, y).map(|c| c.id);
    assert_eq!(
        vise(&app, 225.0, 325.0).as_deref(),
        Some("petite"),
        "là où elle se voit"
    );
    assert_eq!(
        vise(&app, 120.0, 220.0).as_deref(),
        Some("grande"),
        "le reste du contenu"
    );
    assert_eq!(
        vise(&app, 600.0, 700.0),
        None,
        "à sa place vraie, rien ne se voit"
    );
    // Une flèche qui en sort part de là où elle se voit.
    use glucose_core::arrow::Noeuds;
    let noeuds = crate::renderer::arrow::NoeudsDuRendu {
        vues: &[],
        board: app.store.active_board().expect("un tableau"),
        index: Some(&app.renderer.spatial_hash),
        typographie: &app.renderer.typography,
        math: &app.renderer.math,
        contournement: Some(app.renderer.contournement()),
    };
    let vue = glucose_core::geometry::Rect::new(200.0, 300.0, 50.0, 50.0);
    assert_eq!(
        noeuds.boite("petite"),
        Some(vue),
        "le bout d'une flèche sortante"
    );
}

/// **Un nœud d'une minimisée suit la souris** : glissé de 20 pixels d'écran, il se déplace de
/// 80 dans son contenu (k = 1/4), demande la sonde à chaque pas — et reste dans la minimisée.
#[test]
fn mode_3_un_noeud_reduit_suit_la_souris() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    // Une voisine du monde dont le bord tombe à 4 unités de la place vraie d'arrivée : l'aimant,
    // qui regarde le monde, l'y collerait — il n'a rien à faire dans une minimisée. Son bas, à 592,
    // fait face au haut de la petite, à 600 : sans cela, elle n'en serait pas une voisine.
    let mut voisine = Annotation::text("voisine", 584.0, 540.0, "Voisine");
    if let Annotation::Text { width, height, .. } = &mut voisine {
        (*width, *height) = (Some(100.0), Some(30.0));
    }
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(&board, voisine);
    app.store.clear_selection();
    app.ui.smart_align = true;
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    // La petite est une membrane : un premier clic la choisit, au relâchement ; choisie, elle se
    // glisse par son vide (MEMB-SEL-1).
    app.handle_cursor_moved(PhysicalPosition::new(225.0, 325.0));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_mouse_up(MouseButton::Left);
    app.last_click = None;
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_cursor_moved(PhysicalPosition::new(235.0, 325.0));
    let _ = app.prendre_la_demande_de_sonde();
    app.handle_cursor_moved(PhysicalPosition::new(245.0, 325.0));
    // Elle se dessine ailleurs que sa boîte vraie : la sonde la lit là où la minimisée la montre
    // (fiche 281 ; l'image par régions est prouvée par `regions::tests`).
    assert!(
        app.prendre_la_demande_de_sonde(),
        "un pas dans une minimisée"
    );
    app.handle_mouse_up(MouseButton::Left);
    let b = app.store.active_board().expect("un tableau");
    let petite = b.annotation("petite").expect("la petite");
    assert_eq!(
        (petite.x(), petite.y()),
        (580.0, 600.0),
        "20 px d'écran, 80 dans la minimisée"
    );
    assert_eq!(
        petite.membrane_id(),
        Some("grande"),
        "elle reste dans la minimisée"
    );
}

/// **Une minimisée qu'on glisse emporte son contenu à chaque pas** (🐞 381) : la version du document n'avance qu'au relâchement ;
/// sans le geste ouvert dans sa clé, la carte gardait la place d'avant, et le contenu traînait derrière sa membrane.
#[test]
fn mode_3_bug_381_le_contenu_suit_sa_minimisee_pendant_le_glisser() {
    let mut app = app_minimisee();
    let board = app.store.project.active_board_id.clone();
    app.store.clear_selection();
    app.store.select_annotation("m".into(), false);
    let dans_m = |app: &mut crate::app::GlucoseApp| {
        app.renderer
            .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
        let b = app.store.active_board().expect("un tableau");
        let boite = |id: &str| {
            b.annotation(id)
                .and_then(Annotation::rect)
                .expect("sa boîte")
        };
        let vue = app.renderer.reduites.montree("grande", boite("grande"));
        (vue.left - boite("m").left, vue.top - boite("m").top)
    };
    let avant = dans_m(&mut app);
    app.store.begin_live_edit();
    for pas in [(150.0, 0.0), (300.0, 120.0)] {
        app.store.glisser_la_selection(&board, pas);
        let tenue = dans_m(&mut app);
        let ecart = (tenue.0 - avant.0).abs().max((tenue.1 - avant.1).abs());
        assert!(ecart < 1e-6, "à {pas:?} : {tenue:?} au lieu de {avant:?}");
    }
    app.store.cancel_live_edit();
    assert_eq!(dans_m(&mut app), avant, "abandonné, tout revient");
}

/// `app_minimisee`, plus un texte « Un » de 240 × 60 et une membrane « basse » dans la minimisée,
/// tous deux sous le bas de l'écran (900) à leur place vraie, mais vus dans la minimisée : le texte
/// en (200, 375), 60 × 15 ; la basse en (150, 380).
pub(crate) fn app_avec_un_texte_reduit() -> crate::app::GlucoseApp {
    let mut app = app_minimisee();
    app.ui.current_toast = None;
    let board = app.store.project.active_board_id.clone();
    let mut t = Annotation::text("t", 500.0, 900.0, "Un");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(240.0), Some(60.0));
    }
    let mut basse = Annotation::membrane("basse", 200.0, 920.0, 200.0, 60.0);
    for a in [&mut t, &mut basse] {
        a.set_membrane_id(Some("m".into()));
    }
    app.store.add_annotation(&board, t);
    app.store.add_annotation(&board, basse);
    app.store.clear_selection();
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    app
}

/// **Écrire dans un texte réduit** : la main vise ses lettres là où elles se voient, et la vue ne
/// part pas chercher sa place vraie — ni pour sa ligne, ni pour le titre d'une membrane réduite.
#[test]
fn mode_3_ecrire_dans_un_texte_reduit() {
    let mut app = app_avec_un_texte_reduit();
    let vue = app.store.viewport();
    app.start_text_edit("basse".into(), "Basse".into());
    assert_eq!(app.vol.cible(), None, "le titre réduit se voit déjà");
    app.commit_editing();
    app.start_text_edit("t".into(), "Un".into());
    let b = app.store.active_board().expect("un tableau");
    let boite = b
        .annotation("t")
        .and_then(Annotation::rect)
        .expect("sa boîte");
    app.renderer.boite_vivante = Some(("t".into(), boite));
    assert!(app.dans_le_texte_ecrit((210.0, 380.0)), "là où il se voit");
    assert!(
        !app.dans_le_texte_ecrit((510.0, 910.0)),
        "pas à sa place vraie"
    );
    assert_eq!(
        app.offset_under((201.0, 380.0)),
        Some(0),
        "sa première lettre"
    );
    assert_eq!(
        app.offset_under((259.0, 380.0)),
        Some(2),
        "après sa dernière"
    );
    app.apply_text_command(
        crate::interactions::text_edit::keys::Command::Insert("s".into()),
        false,
    );
    assert_eq!(
        app.store.viewport(),
        vue,
        "la ligne écrite se voit : la vue ne bouge pas"
    );
}

/// **La poignée d'un nœud réduit suit la main** : tirée de 20 pixels d'écran, la petite grandit de
/// 80 dans son contenu (k = 1/4).
#[test]
fn mode_3_la_poignee_d_un_noeud_reduit_suit_la_souris() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    app.store.clear_selection();
    app.store.select_annotation("petite".into(), false);
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    // Son coin bas droit se voit en (250, 350).
    app.handle_cursor_moved(PhysicalPosition::new(250.0, 350.0));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    assert!(app.resize_session.is_some(), "la poignée est prise");
    app.handle_cursor_moved(PhysicalPosition::new(260.0, 350.0));
    app.handle_cursor_moved(PhysicalPosition::new(270.0, 350.0));
    app.handle_mouse_up(MouseButton::Left);
    let b = app.store.active_board().expect("un tableau");
    let petite = b
        .annotation("petite")
        .and_then(Annotation::rect)
        .expect("la petite");
    assert_eq!(
        (petite.left, petite.top, petite.width),
        (500.0, 600.0, 280.0),
        "20 px d'écran, 80 dans la minimisée"
    );
}

/// **L'aimant se tait dans une minimisée** : tiré par sa poignée, un nœud réduit ne s'aligne pas sur un
/// nœud du monde qui passe près de sa place vraie, là où rien ne se voit.
#[test]
fn mode_3_une_poignee_reduite_ne_s_aligne_pas_sur_le_monde() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    app.ui.smart_align = true;
    let board = app.store.project.active_board_id.clone();
    let monde = Annotation::membrane("monde", 783.0, 620.0, 100.0, 100.0);
    app.store.add_annotation(&board, monde);
    app.store.clear_selection();
    app.store.select_annotation("petite".into(), false);
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    app.handle_cursor_moved(PhysicalPosition::new(250.0, 350.0));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0 as f32, ECRAN.1 as f32);
    app.handle_cursor_moved(PhysicalPosition::new(270.0, 350.0));
    assert!(app.resize_session.is_some(), "la poignée est prise");
    assert_eq!(app.fantome_du_geste(), None);
}

/// **Le rectangle prend ce qu'il voit** : tracé dans le vide de la minimisée autour de la petite
/// (vue en (200, 300), 50 × 50), il la prend, avec la flèche qui en part vers « u » — et ni la
/// grande ni la minimisée, qui l'entourent là où elles se voient. À leur place vraie, rien.
#[test]
fn mode_3_le_rectangle_prend_ce_qu_il_voit() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    let board = app.store.project.active_board_id.clone();
    // « u » en (800, 680) vrai, vu en (275, 320) ; la flèche, vue de (250, 325) à (275, 325).
    let mut u = Annotation::text("u", 800.0, 680.0, "U");
    if let Annotation::Text { width, height, .. } = &mut u {
        (*width, *height) = (Some(60.0), Some(40.0));
    }
    let mut f = Annotation::arrow("f", 700.0, 700.0, 800.0, 700.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some("petite".into()), Some("u".into()));
    }
    for mut a in [u, f] {
        a.set_membrane_id(Some("m".into()));
        app.store.add_annotation(&board, a);
    }
    app.store.clear_selection();
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    // Loin du bord de la petite, qui la prendrait d'un geste.
    app.handle_cursor_moved(PhysicalPosition::new(150.0, 250.0));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_cursor_moved(PhysicalPosition::new(225.0, 325.0));
    app.handle_cursor_moved(PhysicalPosition::new(260.0, 360.0));
    app.handle_mouse_up(MouseButton::Left);
    let mut pris: Vec<&str> = (app.store.selected_annotation_ids.iter())
        .map(String::as_str)
        .collect();
    pris.sort_unstable();
    assert_eq!(pris, ["f", "petite"]);
    // Tracé dans le vide de la petite, là où elle se voit : elle l'entoure, il ne la prend pas.
    app.store.clear_selection();
    app.handle_cursor_moved(PhysicalPosition::new(219.0, 319.0));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_cursor_moved(PhysicalPosition::new(225.0, 325.0));
    app.handle_cursor_moved(PhysicalPosition::new(231.0, 331.0));
    app.handle_mouse_up(MouseButton::Left);
    assert!(
        app.store.selected_annotation_ids.is_empty(),
        "la petite entoure ce rectangle : {:?}",
        app.store.selected_annotation_ids
    );
}

/// **Le curseur qui clignote dans un texte réduit se repeint là où il se voit** (fiche 281) : la
/// sonde compare le texte écrit avec son nœud, à la place où la minimisée le montre — pas à sa
/// place vraie, sous le bas de l'écran.
#[test]
fn mode_3_le_curseur_d_un_texte_reduit_se_repeint_ou_il_se_voit() {
    let mut app = app_avec_un_texte_reduit();
    app.start_text_edit("t".into(), "Un".into());
    app.une_image_sans_fenetre(ECRAN);
    let session = app.editing_session.as_mut().expect("une écriture");
    session.curseur_visible = !session.curseur_visible;
    app.sonder();
    app.peindre_ce_qui_a_change(ECRAN, false);
    let par_regions = app.pixmap.as_ref().expect("une image").data().to_vec();
    app.tout_repeindre();
    app.peindre_ce_qui_a_change(ECRAN, false);
    let complete = app.pixmap.as_ref().expect("une image").data();
    let ecarts = par_regions
        .iter()
        .zip(complete)
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(ecarts, 0, "par la sonde ≠ complète (octets)");
}

/// **L'export SVG montre le contenu d'une minimisée** (fiche 278, point 4) : la scène l'a retiré
/// de ses rangs, la sous-vue le porte — l'export doit la poser aussi, à l'échelle réduite.
#[test]
fn mode_3_l_export_svg_montre_le_contenu_d_une_minimisee() {
    let compte = |mode| {
        let store = document(mode);
        let vue = store.viewport();
        let svg =
            Renderer::new().rendre_en_svg((&store, &mut UiState::new()), vue, ECRAN, &mut |_| None);
        svg.matches("ff0000").count()
    };
    let ouverte = compte(MembraneMode::default());
    let minimisee = compte(MembraneMode::Minimized);
    assert!(
        ouverte > 0,
        "la rouge est dessinée dans une membrane ouverte"
    );
    assert!(minimisee > 0, "la rouge se voit aussi dans la minimisée");
}

/// **Le cadre d'un groupe englobe les boîtes dessinées** (fiche 278, décision du 09/12) : la petite
/// membrane réduite se voit en (200, 300, 50 × 50), sa voisine du monde en (600, 100, 100 × 100) —
/// le cadre est l'union de ces deux boîtes, pas celle de leurs places vraies, et sans coins à
/// attraper (ils vivraient à la place vraie : un coin dessiné que nulle souris n'atteint).
#[test]
fn mode_3_le_cadre_du_groupe_englobe_les_boites_dessinees() {
    let mut app = app_minimisee();
    let board = app.store.project.active_board_id.clone();
    app.store.add_annotation(
        &board,
        Annotation::membrane("dehors", 600.0, 100.0, 100.0, 100.0),
    );
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    app.store.select_annotation("petite".into(), false);
    app.store.select_annotation("dehors".into(), true);
    let carte = app.renderer.reduites.carte();
    let (cadre, s_attrape) =
        crate::renderer::reduites::emprise_du_groupe_dessinee(&app.store, carte)
            .expect("deux nœuds : un groupe");
    let dessine = glucose_core::geometry::Rect::new(200.0, 100.0, 500.0, 250.0);
    assert_eq!(cadre, dessine, "l'union des boîtes dessinées");
    assert!(!s_attrape, "un nœud réduit : un cadre sans coins");
    assert!(
        app.emprise_du_groupe().is_none(),
        "le clic lit la même réponse"
    );
    // Sans nœud réduit, rien ne change : le cadre du noyau, avec ses coins.
    app.store.select_annotation("dehors".into(), false);
    app.store.select_annotation("m".into(), true);
    let carte = app.renderer.reduites.carte();
    let (_, s_attrape) = crate::renderer::reduites::emprise_du_groupe_dessinee(&app.store, carte)
        .expect("deux nœuds");
    assert!(s_attrape, "deux nœuds du monde : le cadre ordinaire");
}

/// **Lâcher un nœud libre sur une minimisée : il reste sous la main** (fiche 278, tranche 1). Un
/// texte du monde glissé à la souris jusque dans la minimisée y entre, garde sa taille vraie, et
/// son centre vu est celui du lâcher — il ne saute pas.
#[test]
fn mode_3_un_noeud_libre_lache_sur_une_minimisee_ne_saute_pas() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    let board = app.store.project.active_board_id.clone();
    let mut libre = Annotation::text("libre", 800.0, 100.0, "Libre");
    if let Annotation::Text { width, height, .. } = &mut libre {
        (*width, *height) = (Some(100.0), Some(30.0));
    }
    app.store.add_annotation(&board, libre);
    app.store.clear_selection();
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    // Saisi par son centre (850, 115), lâché en (150, 250), dans la minimisée mais hors de la petite.
    app.handle_cursor_moved(PhysicalPosition::new(850.0, 115.0));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_cursor_moved(PhysicalPosition::new(500.0, 200.0));
    app.handle_cursor_moved(PhysicalPosition::new(150.0, 250.0));
    app.handle_mouse_up(MouseButton::Left);
    let b = app.store.active_board().expect("un tableau");
    let libre = b.annotation("libre").expect("le texte");
    assert_eq!(
        libre.membrane_id(),
        Some("grande"),
        "rangé dans la minimisée, dans la grande qui s'y voit"
    );
    let r = libre.rect().expect("une boîte");
    assert_eq!((r.width, r.height), (100.0, 30.0), "sa taille vraie");
    let items = glucose_core::membrane_space::items_of_board(b);
    let vus = glucose_core::membrane_space::resolve_items(&items, Default::default());
    let v = &vus["libre"];
    let centre = (v.x + v.width / 2.0, v.y + v.height / 2.0);
    assert!(
        (centre.0 - 150.0).abs() < 1.0 && (centre.1 - 250.0).abs() < 1.0,
        "son centre vu reste sous la main : {centre:?}"
    );
}

/// Un glisser de « petite » (vue en (225, 325), 50 × 50 dans la minimisée) : la main la saisit, et
/// passe par `chemin` sans lâcher. Rend l'application, la main encore appuyée.
fn tenir_la_petite(
    chemin: &[(f64, f64)],
) -> (crate::app::GlucoseApp, glucose_core::types::Project) {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    app.store.clear_selection();
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    // Un premier clic la choisit ; choisie, elle se glisse par son vide (MEMB-SEL-1).
    app.handle_cursor_moved(PhysicalPosition::new(225.0, 325.0));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_mouse_up(MouseButton::Left);
    app.last_click = None;
    let avant = app.store.project.clone();
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    for &(x, y) in chemin {
        app.handle_cursor_moved(PhysicalPosition::new(x, y));
    }
    (app, avant)
}

fn la_petite(app: &crate::app::GlucoseApp) -> (Option<String>, glucose_core::geometry::Rect) {
    let b = app.store.active_board().expect("un tableau");
    let p = b.annotation("petite").expect("la petite");
    (
        p.membrane_id().map(str::to_string),
        p.rect().expect("une boîte"),
    )
}

/// L'échelle de « grande » telle que le rendu la dessinerait : celle de sa sous-vue.
fn echelle_de_la_grande(app: &mut crate::app::GlucoseApp) -> f64 {
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    app.renderer.reduites.de("grande").expect("réduite").echelle
}

/// **Sortir d'une minimisée en glissant** (fiche 278, règle) : un nœud tenu est en
/// transit. Tiré à 600 pixels, il franchit la boîte, reprend sa taille vraie sous la main, et le
/// contenu resté dedans n'a pas bougé — pendant le glisser comme après. Un `Ctrl+Z` le rend dedans.
#[test]
fn mode_3_un_noeud_tenu_sort_de_la_minimisee_et_reprend_sa_taille() {
    use winit::event::MouseButton;
    let (mut app, avant) = tenir_la_petite(&[(235.0, 325.0), (245.0, 325.0)]);
    let k0 = echelle_de_la_grande(&mut app);
    assert!((k0 - 0.25).abs() < 1e-9);
    // Un peu plus loin dans la boîte : toujours membre, toujours réduite.
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(260.0, 325.0));
    assert_eq!(la_petite(&app).0.as_deref(), Some("grande"));
    // Elle franchit la boîte (qui s'arrête à x = 300 + P) : libre, sa taille vraie, sous la main —
    // à y = 350, son bas (450) loin de celui de la boîte (432), que l'aimant prendrait.
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(500.0, 350.0));
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(850.0, 350.0));
    let (membrane, boite) = la_petite(&app);
    assert_eq!(membrane, None, "sortie de la minimisée, mains pleines");
    assert_eq!(
        (boite.width, boite.height),
        (200.0, 200.0),
        "sa taille vraie"
    );
    let centre = (
        boite.left + boite.width / 2.0,
        boite.top + boite.height / 2.0,
    );
    assert!(
        (centre.0 - 850.0).abs() <= 4.0 && (centre.1 - 350.0).abs() <= 4.0,
        "sous la main : {centre:?}"
    );
    assert!(
        (echelle_de_la_grande(&mut app) - k0).abs() < 1e-9,
        "le contenu ne bouge pas sous la main"
    );
    // Et le rendu la voit sortie : sa carte n'est pas celle d'avant le dépôt (vu au pilote : le
    // geste n'est pas clos, la version du document n'a pas bougé).
    assert!(
        app.renderer.reduites.de("petite").is_none(),
        "le rendu dessine encore la petite réduite"
    );
    app.handle_mouse_up(MouseButton::Left);
    assert_eq!(la_petite(&app).0, None);
    assert!(app.store.undo(), "un seul Ctrl+Z");
    assert!(app.store.project == avant, "il la rend dedans, à sa place");
}

/// **Quel que soit le nombre de pas déjà dessinés**, la carte se refait quand un nœud tenu sort : après le dépôt, les pas
/// d'avant se fondent en un seul, et le geste peut se retrouver aussi long qu'à la dernière image.
#[test]
fn mode_3_le_rendu_voit_sortir_un_noeud_apres_n_importe_combien_de_pas() {
    for pas in 1..=6 {
        let chemin: Vec<_> = (1..=pas)
            .map(|k| (225.0 + 8.0 * f64::from(k), 325.0))
            .collect();
        let (mut app, _) = tenir_la_petite(&chemin);
        echelle_de_la_grande(&mut app);
        // Deux mouvements entre deux images : le second fond les pas d'avant.
        app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(840.0, 350.0));
        app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(850.0, 350.0));
        assert_eq!(la_petite(&app).0, None, "{pas} pas : sortie");
        echelle_de_la_grande(&mut app);
        let encore = app.renderer.reduites.de("petite").is_some();
        assert!(!encore, "{pas} pas : dessinée encore réduite");
    }
}

/// **Entrer puis ressortir sans lâcher ne change rien** : la main revient où elle a pris, le nœud
/// retrouve son appartenance et (à un pixel d'écran près) sa place.
#[test]
fn mode_3_entrer_puis_ressortir_sans_lacher_ne_change_rien() {
    use winit::event::MouseButton;
    let (mut app, avant) = tenir_la_petite(&[(235.0, 325.0), (245.0, 325.0)]);
    for x in [500.0, 800.0, 500.0, 250.0, 225.0] {
        app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(x, 325.0));
    }
    app.handle_mouse_up(MouseButton::Left);
    let (membrane, boite) = la_petite(&app);
    assert_eq!(membrane.as_deref(), Some("grande"), "rentrée");
    assert_eq!(
        (boite.width, boite.height),
        (200.0, 200.0),
        "taille vraie intacte"
    );
    assert!(
        (boite.left - 500.0).abs() <= 8.0 && (boite.top - 600.0).abs() <= 8.0,
        "même place, à l'arrondi du pixel près : {boite:?}"
    );
    assert!(app.store.undo());
    assert!(app.store.project == avant, "un seul Ctrl+Z rend tout");
}

/// **La poignée d'une minimisée s'attrape à son coin, la marge au-delà de son contenu** : tirer le
/// coin bas droit de 100 pixels élargit la boîte, et `k` suit — il dézoome d'abord (la valeur la
/// plus courte : `min(largeur, hauteur) − marge, / étendue`), jusqu'à 1, puis la boîte seule
/// s'étire (fiche 278, « les poignées dézooment avant d'étirer »).
#[test]
fn mode_3_la_poignee_d_une_minimisee_dezoome_puis_etire() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    app.store.clear_selection();
    app.store.select_annotation("m".into(), false);
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    let echelle = |app: &mut crate::app::GlucoseApp| {
        app.renderer
            .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
        app.renderer.reduites.de("grande").expect("réduite").k
    };
    assert!((echelle(&mut app) - 0.25).abs() < 1e-9);
    // Son coin bas droit se voit en (300 + P, 400 + P), la marge au-delà du coin de « grande ».
    app.handle_cursor_moved(PhysicalPosition::new(300.0 + P, 400.0 + P));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    assert!(
        app.resize_session.is_some(),
        "la poignée de la minimisée est prise"
    );
    app.handle_cursor_moved(PhysicalPosition::new(350.0 + P, 450.0 + P));
    app.handle_cursor_moved(PhysicalPosition::new(400.0 + P, 500.0 + P));
    app.handle_mouse_up(MouseButton::Left);
    let m = app
        .store
        .active_board()
        .and_then(|b| b.annotation("m"))
        .and_then(Annotation::rect)
        .expect("m");
    assert_eq!(
        (m.width, m.height),
        (300.0 + 2.0 * P, 300.0 + 2.0 * P),
        "la boîte s'est élargie"
    );
    assert!(
        (echelle(&mut app) - 0.375).abs() < 1e-9,
        "300 / 800 : le contenu dézoome"
    );
}

/// **La sélection est un seul objet en transit : le curseur décide** (règle). Deux
/// nœuds de la minimisée glissés ensemble sortent ensemble quand la main franchit la boîte, d'un
/// bloc (leur écart vrai est gardé, leurs tailles sont les vraies), et rentrent ensemble — jamais
/// un dedans et un dehors.
#[test]
fn mode_3_une_selection_en_transit_suit_la_main() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    let board = app.store.project.active_board_id.clone();
    let mut sœur = Annotation::text("soeur", 300.0, 400.0, "Sœur");
    if let Annotation::Text { width, height, .. } = &mut sœur {
        (*width, *height) = (Some(100.0), Some(30.0));
    }
    sœur.set_membrane_id(Some("grande".into()));
    app.store.add_annotation(&board, sœur);
    app.store.clear_selection();
    app.store.select_annotation("petite".into(), false);
    app.store.select_annotation("soeur".into(), true);
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
    let etat = |app: &crate::app::GlucoseApp| {
        let b = app.store.active_board().expect("un tableau");
        ["petite", "soeur"].map(|id| {
            let a = b.annotation(id).expect("nœud");
            (
                a.membrane_id().map(str::to_string),
                a.rect().expect("boîte"),
            )
        })
    };
    let avant = etat(&app);
    assert_eq!(avant[0].0.as_deref(), Some("grande"));
    // « petite » se voit en (200..250, 300..350) : on la saisit par son vide, on sort la main.
    app.last_click = None;
    app.handle_cursor_moved(PhysicalPosition::new(225.0, 325.0));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    assert!(app.is_dragging_item, "le groupe est saisi");
    app.handle_cursor_moved(PhysicalPosition::new(235.0, 325.0));
    app.handle_cursor_moved(PhysicalPosition::new(700.0, 600.0));
    let dehors = etat(&app);
    assert_eq!(
        (dehors[0].0.clone(), dehors[1].0.clone()),
        (None, None),
        "tous dehors"
    );
    assert_eq!(dehors[0].1.width, 200.0, "tailles vraies");
    // D'un bloc : l'écart vrai entre eux n'a pas changé.
    let ecart = |e: &[(Option<String>, glucose_core::geometry::Rect); 2]| {
        (e[1].1.left - e[0].1.left, e[1].1.top - e[0].1.top)
    };
    let (e0, e1) = (ecart(&avant), ecart(&dehors));
    assert!(
        (e0.0 - e1.0).abs() < 1e-6 && (e0.1 - e1.1).abs() < 1e-6,
        "{e0:?} {e1:?}"
    );
    // La main revient dedans : tous dedans.
    app.handle_cursor_moved(PhysicalPosition::new(200.0, 300.0));
    app.handle_mouse_up(MouseButton::Left);
    let apres = etat(&app);
    assert_eq!(
        (apres[0].0.as_deref(), apres[1].0.as_deref()),
        (Some("grande"), Some("grande")),
        "la main dedans : tous dedans"
    );
}

/// Une minimisée 400 × 400 utiles (plus sa marge) en (100, 200) dont le contenu « grande »
/// (1 600 × 1 600) la remplit jusqu'à la marge, `k` = 1/4. La vue est à l'échelle `zoom`.
fn app_coin_commun(zoom: f64, avec_textes: bool) -> crate::app::GlucoseApp {
    let mut app = crate::app::GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations.clear();
    }
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: zoom,
    };
    app.store.set_viewport(&board, vue);
    let mut m = Annotation::membrane("m", 100.0 - P, 200.0 - P, 400.0 + 2.0 * P, 400.0 + 2.0 * P);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    let mut grande = Annotation::membrane("grande", 100.0, 200.0, 1600.0, 1600.0);
    grande.set_membrane_id(Some("m".into()));
    app.store.add_annotation(&board, m);
    app.store.add_annotation(&board, grande);
    if avec_textes {
        for i in 0..20 {
            let (x, y) = (
                120.0 + 70.0 * f64::from(i % 5),
                220.0 + 70.0 * f64::from(i / 5),
            );
            let mut t = Annotation::text(format!("t{i}"), x, y, "Texte");
            t.set_membrane_id(Some("grande".into()));
            app.store.add_annotation(&board, t);
        }
    }
    app.store.clear_selection();
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    app
}

fn boite_de(app: &crate::app::GlucoseApp, id: &str) -> glucose_core::geometry::Rect {
    (app.store.active_board())
        .and_then(|b| b.annotation(id))
        .and_then(Annotation::rect)
        .expect("une boîte")
}

/// **Ce qu'on voit au moment du lâcher est ce qui reste** : la boîte d'une minimisée
/// tirée par sa poignée est la même juste avant et juste après le lâcher, à toute échelle de vue,
/// avec ou sans contenu ; et un Ctrl+Z rend celle du départ.
#[test]
fn mode_3_la_boite_au_lacher_est_celle_qu_on_tenait() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    for (zoom, textes) in [(1.0, false), (1.0, true), (2.2, false), (2.2, true)] {
        let mut app = app_coin_commun(zoom, textes);
        app.store.select_annotation("m".into(), false);
        let ecran = (ECRAN.0 as f32, ECRAN.1 as f32);
        let (cx, cy) = ((500.0 + P) * zoom, (600.0 + P) * zoom);
        let depart = boite_de(&app, "m");
        app.handle_cursor_moved(PhysicalPosition::new(cx, cy));
        app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
        assert!(
            app.resize_session.is_some(),
            "la poignée est prise (zoom {zoom})"
        );
        app.handle_cursor_moved(PhysicalPosition::new(cx + 50.0, cy + 20.0));
        app.handle_cursor_moved(PhysicalPosition::new(cx + 103.0, cy + 47.0));
        let tenue = boite_de(&app, "m");
        assert!(
            tenue.width > depart.width,
            "elle s'est élargie (zoom {zoom})"
        );
        app.handle_mouse_up(MouseButton::Left);
        assert_eq!(boite_de(&app, "m"), tenue, "zoom {zoom}, textes {textes}");
        assert!(app.store.undo());
        assert_eq!(boite_de(&app, "m"), depart, "un Ctrl+Z rend le départ");
    }
}

/// **Franchir la boîte lance l'entrée animée** : tenu dans la minimisée, rien ; la main en
/// sort, l'objet prend en douceur sa taille vraie.
#[test]
fn mode_3_l_objet_tenu_qui_franchit_la_boite_lance_son_entree() {
    use winit::dpi::PhysicalPosition;
    let (mut app, _) = tenir_la_petite(&[(226.0, 325.0)]);
    app.renderer.horloge_ms = Some(1000.0);
    assert!(!app.renderer.reduites.entree_en_cours(), "encore dedans");
    app.handle_cursor_moved(PhysicalPosition::new(500.0, 325.0));
    assert!(
        app.renderer.reduites.entree_en_cours(),
        "sortie : l'entrée court"
    );
}

/// **Ce qu'on attrape au bord d'une minimisée pleine ne dépend pas du zoom** (L4, ordre du
/// 09/12) : « grande » remplit exactement `m` ; le clic à 1 pixel dehors, sur le bord et à 1 pixel
/// dedans prend les mêmes nœuds à l'échelle 1 et à 2,07 (celle du pilote).
#[test]
fn mode_3_le_bord_pris_ne_depend_pas_du_zoom() {
    // Le contenu remplit exactement, ou à 4 puis 20 unités (1 et 5 de la boîte vue, k = 1/4) du bord.
    for decalage in [0.0, 4.0, 20.0] {
        le_bord_est_a_m(decalage);
    }
}

fn le_bord_est_a_m(decalage: f64) {
    let au_zoom = |s: f64| {
        let mut app = app_minimisee();
        if decalage > 0.0 {
            let board = app.store.project.active_board_id.clone();
            app.store.remove_annotations(&board, &["grande"]);
            let mut g = Annotation::membrane(
                "grande",
                100.0 + decalage,
                200.0 + decalage,
                800.0 - decalage,
                800.0 - decalage,
            );
            g.set_membrane_id(Some("m".into()));
            app.store.add_annotation(&board, g);
        }
        let board = app.store.project.active_board_id.clone();
        let vue = Viewport {
            x: 0.0,
            y: 0.0,
            scale: s,
        };
        app.store.set_viewport(&board, vue);
        app.renderer
            .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
        // Le bord gauche de `m` est en x = 100 − P ; quatre clics à pas d'écran égaux.
        [-1.0, 0.0, 1.0, 3.0].map(|px| {
            app.pick_candidates_at(100.0 - P + px / s, 300.0)
                .into_iter()
                .map(|c| c.id)
                .collect::<Vec<_>>()
        })
    };
    // Le bord est à `m`, à tout zoom ; « grande » reste attrapable dans son corps.
    for pile in au_zoom(1.0).into_iter().chain(au_zoom(2.07)) {
        assert_eq!(pile.first().map(String::as_str), Some("m"), "{pile:?}");
    }
}

/// **🐞 129 — au dézoom, la poignée d'une minimisée passe encore avant son contenu** (PICK-1, loi
/// L4). Depuis que la minimisée garde la marge de la membrane (`c8236eb3`, fiche 313), son coin est
/// à `P` = 32 unités du coin de son contenu : à l'échelle 1, plus loin que la prise de la poignée
/// (24 px), et l'épreuve d'au-dessus n'avait plus rien sous la main. La marge suit le zoom, la prise
/// non : à l'échelle 1/2, la marge fait 16 px, et le coin de « grande » est sous la poignée.
#[test]
fn mode_3_bug_129_au_dezoom_la_poignee_d_une_minimisee_passe_avant_son_contenu() {
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = app_minimisee();
    let board = app.store.project.active_board_id.clone();
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 0.5,
    };
    app.store.set_viewport(&board, vue);
    app.store.clear_selection();
    app.store.select_annotation("m".into(), false);
    app.renderer
        .cadrer(&app.store, ECRAN, 0.0, Cadrage::plein());
    // Le coin de « grande », dessiné au coin intérieur de la minimisée : (300, 400) / 2.
    let main = (150.0, 200.0);
    let pile = app.pick_candidates_at(2.0 * main.0, 2.0 * main.1);
    assert!(
        pile.iter().any(|c| c.id == "grande"),
        "le contenu n'est pas sous la main : l'épreuve serait aveugle, {pile:?}"
    );
    app.handle_cursor_moved(PhysicalPosition::new(main.0, main.1));
    app.handle_mouse_down(MouseButton::Left, ECRAN.0 as f32, ECRAN.1 as f32);
    assert!(
        app.resize_session.is_some(),
        "la poignée de la minimisée passe avant son contenu"
    );
}

/// **🐞 368 — le cadre du groupe se dessine une fois**, autour des nœuds choisis. Une minimisée visible en laissait une copie à son
/// échelle : deux notes en (700, 100) et (1000, 100), choisies, et un trait en (250, 175), dans le vide.
#[test]
fn mode_3_bug_368_le_cadre_du_groupe_ne_se_redessine_pas_dans_une_minimisee() {
    let mut store = document(MembraneMode::Minimized);
    let board = store.project.active_board_id.clone();
    for (id, x) in [("n1", 700.0), ("n2", 1000.0)] {
        store.add_annotation(&board, Annotation::sticky(id, x, 100.0, id));
    }
    store.clear_selection();
    let sans = rendre(&store);
    store.select_annotation("n1".into(), false);
    store.select_annotation("n2".into(), true);
    let avec = rendre(&store);
    let change = |x: u32, y: u32| sans.pixel(x, y) != avec.pixel(x, y);
    assert!((650..1200).any(|x| change(x, 100)), "le vrai cadre se voit");
    // Loin des deux notes, de la barre du haut et des barres du bas : rien ne change quand on les choisit.
    let copie = (0..600).flat_map(|x| (130..700).map(move |y| (x, y)));
    let copie: Vec<(u32, u32)> = copie.filter(|(x, y)| change(*x, *y)).collect();
    assert!(copie.is_empty(), "une copie : {:?}", copie.first());
}
