//! **La repeinte par régions donne l'image du rendu complet** (🐞 50) — chrome comprise : un
//! nœud glissé sous la minimap ne l'efface plus.

use crate::app::GlucoseApp;
use glucose_core::types::{Annotation, Viewport};

/// La fenêtre que l'application croit avoir sans écran — celle où les guides se salissent.
/// Une fenêtre de bureau : la marge des régions est la portée vraie des lueurs (fiche 280),
/// plus de cent pixels à l'échelle 1 — sur 800 × 600, les zones d'un seul pas passaient la
/// moitié de la fenêtre, et la règle d'aire choisissait, à raison, l'image complète.
const TAILLE: (u32, u32) = (
    crate::app::fenetre::TAILLE_INITIALE.0 as u32,
    crate::app::fenetre::TAILLE_INITIALE.1 as u32,
);

/// Une membrane choisie en `(x, y)` ; la vue sans décalage ni zoom, l'aimant coupé, et pas de
/// message d'accueil — il s'efface avec le temps, et deux images ne se ressembleraient plus.
fn application((x, y): (f64, f64)) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.smart_align = false;
    app.ui.current_toast = None;
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.viewport = Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
    }
    app.store
        .add_annotation(&board, Annotation::membrane("m", x, y, 120.0, 70.0));
    app.store.clear_selection();
    app.store.select_annotation("m".into(), false);
    app
}

/// Le premier pixel où deux images diffèrent, et combien diffèrent.
fn ecart(a: &[u8], b: &[u8]) -> Option<((u32, u32), usize)> {
    let differents: Vec<usize> = (0..a.len() / 4)
        .filter(|i| a[i * 4..i * 4 + 4] != b[i * 4..i * 4 + 4])
        .collect();
    let premier = *differents.first()?;
    let (x, y) = (premier as u32 % TAILLE.0, premier as u32 / TAILLE.0);
    Some(((x, y), differents.len()))
}

/// Peint l'image que les gestes ont laissée, comme l'application — salissure et sonde —, en
/// exigeant des régions : une image complète prouverait n'importe quoi. Ses pixels.
fn peindre_par_regions(app: &mut GlucoseApp, quoi: &str) -> Vec<u8> {
    app.peindre_ce_qui_a_change(TAILLE, false);
    let decidees = super::DECIDEES.with(|d| d.borrow_mut().take());
    // Des régions — aucune, si rien n'a changé à l'écran : un relâchement qui ne change rien
    // ne repeint rien.
    assert!(
        matches!(decidees, Some(Some(_))),
        "{quoi} doit se repeindre par régions : {decidees:?}"
    );
    app.pixmap.as_ref().expect("une image").data().to_vec()
}

/// Un pas du glisser vers `a` (en pixels, la vue est l'identité), peint par régions : les
/// pixels de l'image.
fn un_pas(app: &mut GlucoseApp, a: (f64, f64)) -> Vec<u8> {
    app.handle_item_drag_move(a.0, a.1);
    peindre_par_regions(app, "le pas")
}

/// Le même état, peint en entier : l'écart avec l'image peinte par régions.
fn comparer(app: &mut GlucoseApp, par_regions: &[u8]) -> Option<((u32, u32), usize)> {
    app.tout_repeindre();
    app.peindre_ce_qui_a_change(TAILLE, false);
    let complete = app.pixmap.as_ref().expect("une image");
    if let Ok(d) = std::env::var("REGIONS_PNG") {
        let _ = complete.save_png(format!("{d}/complete.png"));
        let taille = tiny_skia::IntSize::from_wh(TAILLE.0, TAILLE.1).expect("une taille");
        let p = tiny_skia::Pixmap::from_vec(par_regions.to_vec(), taille).expect("une image");
        let _ = p.save_png(format!("{d}/regions.png"));
    }
    ecart(par_regions, complete.data())
}

/// Glisse la membrane de `de` à `a` en un pas, peint par régions, puis compare.
fn glisser_et_comparer(
    mut app: GlucoseApp,
    de: (f64, f64),
    a: (f64, f64),
) -> Option<((u32, u32), usize)> {
    app.une_image_sans_fenetre(TAILLE);
    app.init_item_drag(de.0, de.1);
    // Un premier pas : la sonde de la chrome n'a encore rien retenu, toute la chrome y est
    // neuve, et ce pas-là se repeint en entier.
    app.handle_item_drag_move(de.0 + 1.0, de.1 + 1.0);
    app.une_image_sans_fenetre(TAILLE);
    let par_regions = un_pas(&mut app, a);
    comparer(&mut app, &par_regions)
}

#[test]
fn test_bug_50_un_noeud_glisse_sous_la_minimap_ne_l_efface_pas() {
    // Sous la minimap, ancrée au coin bas-droit (`ui::minimap::emprise`) : la région de la
    // scène la recouvre, la chrome doit s'y reposer.
    let app = application((1060.0, 680.0));
    let ecart = glisser_et_comparer(app, (1090.0, 700.0), (1280.0, 820.0));
    assert_eq!(
        ecart, None,
        "par régions ≠ complète (premier pixel, nombre)"
    );
}

/// Une première image, un premier pas (la sonde retient la chrome), puis `changer` — que rien
/// ne salit —, et un second pas loin de la minimap : l'écart avec le rendu complet.
fn changer_la_chrome_pendant_le_geste(
    changer: impl FnOnce(&mut GlucoseApp),
) -> Option<((u32, u32), usize)> {
    let mut app = application((100.0, 120.0));
    app.une_image_sans_fenetre(TAILLE);
    app.init_item_drag(130.0, 140.0);
    let _ = un_pas(&mut app, (140.0, 145.0));
    changer(&mut app);
    let par_regions = un_pas(&mut app, (150.0, 150.0));
    comparer(&mut app, &par_regions)
}

#[test]
fn test_bug_50_un_morceau_de_chrome_qui_change_se_repeint_entier() {
    // La minimap montre le document : un nœud posé loin de la vue la change, loin de la région
    // du glisser. La sonde de la chrome doit voir sa clé neuve.
    let ecart = changer_la_chrome_pendant_le_geste(|app| {
        let board = app.store.project.active_board_id.clone();
        let loin = Annotation::membrane("loin", 3000.0, 2000.0, 400.0, 300.0);
        app.store.add_annotation(&board, loin);
        app.store.clear_selection();
        app.store.select_annotation("m".into(), false);
    });
    assert_eq!(
        ecart, None,
        "par régions ≠ complète (premier pixel, nombre)"
    );
}

#[test]
fn test_bug_50_un_morceau_de_chrome_qui_bouge_efface_sa_place_d_avant() {
    // La minimap s'accroche au coin que le système laisse : la marge de droite la déplace,
    // sans la redessiner. Sa place d'avant doit se repeindre, sinon elle y reste en double.
    let ecart = changer_la_chrome_pendant_le_geste(|app| app.ui.marges.droite = 60.0);
    assert_eq!(
        ecart, None,
        "par régions ≠ complète (premier pixel, nombre)"
    );
}

#[test]
fn test_bug_50_le_trait_d_un_guide_se_repeint_d_un_bord_a_l_autre() {
    // Une voisine à x = 400 : glissée de 297 px, la membrane s'y aimante, et le guide traverse
    // l'écran de la bande au bas — loin de la région du nœud. Le trait seul est sale.
    let mut app = application((100.0, 120.0));
    app.ui.smart_align = true;
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::membrane("n", 400.0, 300.0, 120.0, 70.0));
    app.store.clear_selection();
    app.store.select_annotation("m".into(), false);
    let ecart = glisser_et_comparer(app, (130.0, 140.0), (427.0, 150.0));
    assert_eq!(
        ecart, None,
        "par régions ≠ complète (premier pixel, nombre)"
    );
}

#[test]
fn test_bug_50_le_lisere_du_passe_refuse_les_regions() {
    // La sonde ne voit pas le liseré : tant qu'il se montre, tout se repeint.
    let mut app = application((100.0, 120.0));
    app.dock_manager.temps.regarde = Some(0);
    let region = crate::salissure::Region {
        x: 10,
        y: 10,
        largeur: 10,
        hauteur: 10,
    };
    assert_eq!(app.avec_la_chrome_changee(vec![region], TAILLE), None);
    app.dock_manager.temps.regarde = None;
    assert!(app.avec_la_chrome_changee(vec![region], TAILLE).is_some());
}

#[test]
fn test_bug_50_un_morceau_de_chrome_qui_disparait_efface_sa_place() {
    // Plus rien de choisi : la barre d'action et la barre de couleur s'en vont. Leur place
    // d'avant doit se repeindre, sinon elles restent à l'écran.
    let ecart = changer_la_chrome_pendant_le_geste(|app| app.store.clear_selection());
    assert_eq!(
        ecart, None,
        "par régions ≠ complète (premier pixel, nombre)"
    );
}

/// **La lueur d'un texte glissé s'efface jusqu'au bout de son flou** (fiche 280) : la marge des
/// régions valait deux dilatations, et la queue du flou passait au-delà — vu au pilote, un
/// rectangle net dans le halo, là où la région d'un guide la recoupait. Les épreuves d'avant
/// glissaient une membrane, qui n'a pas de lueur.
#[test]
fn test_bug_50_la_lueur_d_un_texte_glisse_s_efface_jusqu_au_bout() {
    let mut app = application((100.0, 120.0));
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app.store
        .add_annotation(&board, Annotation::text("t", 200.0, 200.0, "une lueur"));
    app.store.clear_selection();
    app.store.select_annotation("t".into(), false);
    let ecart = glisser_et_comparer(app, (210.0, 210.0), (330.0, 300.0));
    assert_eq!(
        ecart, None,
        "par régions ≠ complète (premier pixel, nombre)"
    );
}

/// **Un texte à lueur**, rien de choisi, l'aimant actif — le cas du banc (fiche 281) : l'angle
/// mort des épreuves de la fiche 279 était un nœud sans lueur.
fn un_texte_a_lueur() -> GlucoseApp {
    let mut app = application((100.0, 120.0));
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    let t = Annotation::text("t", 300.0, 300.0, "une lueur");
    app.store.add_annotation(&board, t);
    app.store.clear_selection();
    app.ui.smart_align = true;
    app
}

/// La main se pose en `(x, y)` (la vue est l'identité), et l'image s'y accorde, entière.
fn la_main_en(app: &mut GlucoseApp, (x, y): (f64, f64)) {
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(x, y));
    app.une_image_sans_fenetre(TAILLE);
    let _ = super::DECIDEES.with(|d| d.borrow_mut().take());
}

fn appuyer(app: &mut GlucoseApp) {
    let (l, h) = (TAILLE.0 as f32, TAILLE.1 as f32);
    app.handle_mouse_down(winit::event::MouseButton::Left, l, h);
}

fn relacher(app: &mut GlucoseApp) {
    app.handle_mouse_up(winit::event::MouseButton::Left);
}

/// L'image peinte par régions est-elle celle du rendu complet ?
fn juste(app: &mut GlucoseApp, quoi: &str) {
    let par_regions = peindre_par_regions(app, quoi);
    let ecart = comparer(app, &par_regions);
    assert_eq!(
        ecart, None,
        "{quoi} : par régions ≠ complète (premier pixel, nombre)"
    );
}

#[test]
fn test_bug_50_l_appui_et_le_relachement_qui_choisissent_un_texte() {
    // L'appui choisit le texte (sa lueur, son cadre, ses poignées, la barre d'action) ; le
    // relâchement finit le geste. Chacun repeint ce qu'il change, et rien de l'écran entier.
    let mut app = un_texte_a_lueur();
    la_main_en(&mut app, (320.0, 310.0));
    appuyer(&mut app);
    juste(&mut app, "l'appui");
    relacher(&mut app);
    juste(&mut app, "le relâchement");
}

#[test]
fn test_bug_50_un_clic_dans_le_vide_retire_la_selection() {
    // Le texte choisi, un clic loin de lui : sa lueur et ses ornements s'en vont, la barre
    // d'action aussi — l'appui et le relâchement peints ensemble, comme une image qui les suit.
    let mut app = un_texte_a_lueur();
    app.store.select_annotation("t".into(), false);
    la_main_en(&mut app, (900.0, 600.0));
    appuyer(&mut app);
    relacher(&mut app);
    juste(&mut app, "le clic dans le vide");
}

#[test]
fn test_bug_50_glisser_un_texte_a_lueur_de_l_appui_au_relachement() {
    // Le geste entier du banc : l'appui, le premier pas, un pas, le relâchement — chacun par
    // régions, chacun juste au pixel.
    let mut app = un_texte_a_lueur();
    la_main_en(&mut app, (320.0, 310.0));
    appuyer(&mut app);
    juste(&mut app, "l'appui");
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(335.0, 318.0));
    juste(&mut app, "le premier pas");
    app.handle_cursor_moved(winit::dpi::PhysicalPosition::new(360.0, 330.0));
    juste(&mut app, "un pas");
    relacher(&mut app);
    juste(&mut app, "le relâchement");
}

#[test]
fn test_bug_50_une_lettre_tapee_ne_repeint_que_son_texte() {
    // Taper dans un texte à lueur (fiche 281) : la lettre, le texte qui grandit, sa lueur —
    // par régions, au pixel près ; puis effacer.
    use crate::interactions::text_edit::keys::Command;
    use glucose_core::text::selection::{Direction, Motion};
    let mut app = un_texte_a_lueur();
    app.start_text_edit("t".into(), "une lueur".into());
    app.une_image_sans_fenetre(TAILLE);
    let _ = super::DECIDEES.with(|d| d.borrow_mut().take());
    app.apply_text_command(Command::Insert(" qui grandit".into()), false);
    juste(&mut app, "une lettre");
    app.apply_text_command(Command::Delete(Motion::Char, Direction::Backward), false);
    juste(&mut app, "une lettre effacée");
}

/// L'image entière, au repos : ce qu'elle a décidé s'oublie — la suivante se juge seule.
fn au_repos(app: &mut GlucoseApp) {
    app.une_image_sans_fenetre(TAILLE);
    let _ = super::DECIDEES.with(|d| d.borrow_mut().take());
}

#[test]
fn test_bug_50_colorer_un_texte_a_lueur() {
    // Un geste du clic qui ne change que le document (fiche 281) : la couleur, sa lueur.
    let mut app = un_texte_a_lueur();
    app.store.select_annotation("t".into(), false);
    au_repos(&mut app);
    assert!(app.colorer_la_selection(Some(2)), "le texte se colore");
    juste(&mut app, "la couleur");
}

#[test]
fn test_bug_50_tirer_un_coude() {
    // Un coude tiré sur une flèche entre deux textes à lueur, puis lâché (fiche 281).
    let mut app = un_texte_a_lueur();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, Annotation::text("u", 800.0, 300.0, "l'autre"));
    let mut f = Annotation::arrow("f", 400.0, 320.0, 800.0, 320.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut f
    {
        (*source_id, *target_id) = (Some("t".into()), Some("u".into()));
    }
    app.store.add_annotation(&board, f);
    app.store.select_annotation("f".into(), false);
    au_repos(&mut app);
    // Le milieu de la flèche, là où elle se dessine : sa poignée.
    let (mx, my) = {
        let b = app.store.active_board().expect("un tableau");
        let f = b.annotation("f").expect("la flèche");
        let e = glucose_core::arrow::encre_vue(f, app.renderer.noeuds_du_rendu(b));
        (e.left + e.width / 2.0, e.top + e.height / 2.0)
    };
    assert!(
        app.begin_arrow_bend(mx, my),
        "le coude naît en ({mx}, {my})"
    );
    juste(&mut app, "le coude qui naît");
    app.update_bend(mx, my + 100.0);
    juste(&mut app, "le coude tiré");
    app.finish_bend();
    juste(&mut app, "le coude lâché");
}
