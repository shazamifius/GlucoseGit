//! **La repeinte par régions donne l'image du rendu complet** (🐞 50) — chrome comprise : un
//! nœud glissé sous la minimap ne l'efface plus.

use crate::app::GlucoseApp;
use crate::salissure::Region;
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

/// Une minicarte de passage s'en va sans que rien d'autre ne change : sa place se repeint.
#[test]
fn minicarte_575_partie_elle_ne_laisse_rien() {
    use crate::ui::minimap::presence::{Presence, Quand};
    let ecart = changer_la_chrome_pendant_le_geste(|app| {
        app.ui.minicarte.presence = Presence::de(Quand::Jamais);
    });
    assert_eq!(
        ecart, None,
        "par régions ≠ complète (premier pixel, nombre)"
    );
}

/// **Pendant qu'elle s'efface**, ses pixels restent les mêmes : c'est son opacité qui doit la faire repeindre.
#[test]
fn minicarte_575_qui_s_efface_se_repeint() {
    use crate::ui::minimap::presence::{Presence, Quand};
    use std::time::{Duration, Instant};
    let mut app = application((100.0, 120.0));
    app.une_image_sans_fenetre(TAILLE);
    app.ui.minicarte.presence = Presence::de(Quand::QuandCaBouge);
    let il_y_a = Instant::now().checked_sub(Duration::from_millis(1100));
    app.ui
        .minicarte
        .presence
        .eveiller(il_y_a.expect("une heure"));
    app.chrome_changee(TAILLE);
    let (x, y) = (TAILLE.0 - 60, TAILLE.1 - 60);
    std::thread::sleep(Duration::from_millis(20));
    let changees = app.chrome_changee(TAILLE).expect("la sonde");
    let elle =
        |r: &Region| (r.x..r.x + r.largeur).contains(&x) && (r.y..r.y + r.hauteur).contains(&y);
    assert!(changees.iter().any(elle), "{changees:?}");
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

/// Un tableau à défiler : des textes à lueur aux bords, sous la bande, sous la minimap, et une vue
/// dont la place n'est pas entière — la phase sous le pixel doit survivre au décalage.
fn un_tableau_a_defiler() -> GlucoseApp {
    let mut app = un_texte_a_lueur();
    let board = app.store.project.active_board_id.clone();
    let places = [
        (5.0, 30.0),
        (1380.0, 500.0),
        (700.0, 870.0),
        (1300.0, 820.0),
        (40.0, 700.0),
    ];
    for (i, (x, y)) in places.into_iter().enumerate() {
        let t = Annotation::text(format!("t{i}"), x, y, "une lueur au bord");
        app.store.add_annotation(&board, t);
    }
    if let Some(b) = app.store.active_board_mut() {
        b.viewport = Viewport {
            x: 0.37,
            y: 0.61,
            scale: 1.0,
        };
    }
    pret_a_defiler(&mut app);
    app
}

/// L'image du repos, comme l'application la peint : la caméra y note la vue du repos, dont les
/// composants se posent pendant le geste (REPOS-4).
fn pret_a_defiler(app: &mut GlucoseApp) {
    app.bouger_la_camera(TAILLE.0, TAILLE.1);
    au_repos(app);
}

/// La main fait glisser la vue de `d` pixels, comme le bouton du milieu : l'image se décale, et
/// seule sa bande découverte se repeint — au pixel près du rendu complet.
fn defiler(app: &mut GlucoseApp, d: (f64, f64)) {
    app.handle_pan_move(d.0, d.1);
    app.bouger_la_camera(TAILLE.0, TAILLE.1);
    let quoi = format!("défiler de {d:?}");
    let par_regions = peindre_par_regions(app, &quoi);
    comparer(app, &par_regions);
    let complete = app.pixmap.as_ref().expect("une image").data();
    let ecarts: Vec<u8> = (par_regions.iter().zip(complete))
        .map(|(a, b)| a.abs_diff(*b))
        .filter(|e| *e > 0)
        .collect();
    // Un sous-échantillon, sur seize, au raccord d'un arc et de son trait : trois couleurs d'un pixel, jamais davantage.
    assert!(
        ecarts.len() <= 3 && ecarts.iter().all(|e| *e <= 16),
        "{quoi} : {ecarts:?}"
    );
}

/// **🐞 53 — défiler décale l'image d'avant** : chaque sens, les deux à la fois, une fraction de
/// pixel (la souris la retient), un grand pas ; la bande, la minimap et les panneaux restent
/// fixes à l'écran, un texte déborde à droite tout du long.
///
/// Le rendu complet n'est exact qu'à un sous-échantillon près d'une translation entière à
/// l'autre : un pixel l'admet (l'anneau du 475 y tombe à chaque pas). Et une région qui coupe une courbe la rastérise autrement que lui (fiche 282 :
/// tiny-skia coupe aux extrêmes les courbes d'une forme qui déborde du tampon). Ces pas-ci n'y
/// tombent pas ; l'épreuve suivante prouve le mécanisme pour tout pas, et celle
/// d'après, que l'image d'arrêt est le rendu complet.
#[test]
fn test_bug_53_defiler_decale_l_image_au_pixel_pres() {
    let mut app = un_tableau_a_defiler();
    for d in [
        (7.0, 0.0),
        (0.0, -5.0),
        (-12.0, 9.0),
        (3.4, 2.6),
        (0.0, 40.0),
    ] {
        defiler(&mut app, d);
    }
}

/// **Une minimisée défile avec le monde** : ce qu'elle montre glisse avec l'image d'avant.
#[test]
fn test_bug_53_defiler_sur_une_minimisee() {
    let mut app = crate::renderer::reduites::tests::app_avec_un_texte_reduit();
    pret_a_defiler(&mut app);
    for d in [(6.0, -4.0), (-15.0, 11.0)] {
        defiler(&mut app, d);
    }
}

/// **Pour tout pas, hors des régions repeintes, l'image est exactement l'image d'avant décalée**,
/// et chaque pixel que le décalage découvre est dans une région — sans tolérance, même là où le
/// rendu complet change d'un sous-échantillon (une forme qui passe le bord, une courbe).
#[test]
fn test_bug_53_hors_des_regions_l_image_d_avant_glisse_exactement() {
    let mut app = un_tableau_a_defiler();
    for (dx, dy) in [(25_i32, -35_i32), (-60, -45), (40, 30)] {
        let avant = app.pixmap.as_ref().expect("une image").data().to_vec();
        app.handle_pan_move(f64::from(dx), f64::from(dy));
        app.bouger_la_camera(TAILLE.0, TAILLE.1);
        app.peindre_ce_qui_a_change(TAILLE, false);
        let decidees = super::DECIDEES.with(|d| d.borrow_mut().take());
        let regions = decidees
            .flatten()
            .expect("défiler doit se repeindre par régions");
        let image = app.pixmap.as_ref().expect("une image").data().to_vec();
        let dans = |x: i32, y: i32| {
            let dedans = |r: &crate::salissure::Region| {
                let (rx, ry) = (r.x as i32, r.y as i32);
                (rx..rx + r.largeur as i32).contains(&x) && (ry..ry + r.hauteur as i32).contains(&y)
            };
            regions.iter().any(dedans)
        };
        let (l, h) = (TAILLE.0 as i32, TAILLE.1 as i32);
        for y in 0..h {
            for x in 0..l {
                if dans(x, y) {
                    continue;
                }
                let (sx, sy) = (x - dx, y - dy);
                assert!(
                    (0..l).contains(&sx) && (0..h).contains(&sy),
                    "({x}, {y}) est découvert par ({dx}, {dy}) et hors des régions"
                );
                let (i, j) = (((y * l + x) * 4) as usize, ((sy * l + sx) * 4) as usize);
                assert_eq!(
                    image[i..i + 4],
                    avant[j..j + 4],
                    "({x}, {y}) ≠ l'image d'avant décalée"
                );
            }
        }
        au_repos(&mut app);
    }
}

/// **L'image d'arrêt ne repeint rien, et reste le rendu complet** : le geste fini, le regard
/// redevient immobile ; les composants se posaient déjà comme au repos, la sonde ne trouve rien
/// (fiche 282 — à la souris, chaque pas finit ainsi, et tout repeindre doublait le prix du geste).
#[test]
fn test_bug_53_l_image_d_arret_ne_repeint_rien() {
    let mut app = un_tableau_a_defiler();
    for (dx, dy) in [(7.0, 0.0), (0.0, -5.0), (-12.0, 9.0)] {
        app.handle_pan_move(dx, dy);
        app.bouger_la_camera(TAILLE.0, TAILLE.1);
        let _ = peindre_par_regions(&mut app, "défiler");
    }
    let _ = app.prochain_reveil();
    app.bouger_la_camera(TAILLE.0, TAILLE.1);
    let arret = peindre_par_regions(&mut app, "l'arrêt");
    assert_eq!(
        comparer(&mut app, &arret),
        None,
        "l'arrêt ≠ le rendu complet"
    );
}

/// **Ce qui n'est pas un décalage repeint tout** : une vue qui glisse d'une fraction de pixel (la
/// phase de chaque nœud change), et une vue qui glisse pendant qu'autre chose du cadre change.
#[test]
fn test_bug_53_ce_qui_n_est_pas_un_decalage_repeint_tout() {
    let mut app = un_tableau_a_defiler();
    let image = |app: &mut GlucoseApp| {
        app.peindre_ce_qui_a_change(TAILLE, false);
        super::DECIDEES.with(|d| d.borrow_mut().take())
    };
    app.store.pan(3.5, 0.0);
    app.sonder();
    assert_eq!(image(&mut app), Some(None), "une fraction de pixel");
    pret_a_defiler(&mut app);
    app.handle_pan_move(7.0, 0.0);
    app.bouger_la_camera(TAILLE.0, TAILLE.1);
    // Un domaine colore ce qui le porte : il est du cadre, et ne touche pas la chrome.
    app.store.project.domains.push(glucose_core::types::Domain {
        id: "eau@1".into(),
        name: "eau".into(),
        color: "#3366ff".into(),
        icon: "E".into(),
        defini_a: 1,
    });
    assert_eq!(image(&mut app), Some(None), "la vue et un domaine");
}

/// Un sous-échantillon d'antialiasing de tiny-skia, en niveaux sur 255 : il rastérise sur
/// `1 << SUPERSAMPLE_SHIFT` = 4 sous-lignes de 4 sous-colonnes (`scan/path_aa.rs`), 256 / 16.
const UN_SOUS_ECHANTILLON: u8 = 16;

/// Le plus de pixels qu'un pas a changés, mesuré sur les pas de l'épreuve suivante (fiche 282 :
/// 1, 2, 2 pixels d'un niveau) — des contours dont les points, calculés en `f32` à leur place
/// absolue, changent de bits de poids faible. Une région qui coupait une courbe en changeait bien
/// plus (23 pixels, 12 niveaux) : c'était le 🐞 54, réglé depuis — pas le décalage.
const PIXELS_DE_CONTOUR_MESURES: usize = 2;

/// Les pixels où deux images diffèrent : `(x, y, écart le plus grand sur un canal)`.
fn ecarts(a: &[u8], b: &[u8]) -> Vec<(u32, u32, u8)> {
    (0..a.len() / 4)
        .filter_map(|i| {
            let d = (0..4).map(|c| a[i * 4 + c].abs_diff(b[i * 4 + c])).max()?;
            let (x, y) = (i as u32 % TAILLE.0, i as u32 / TAILLE.0);
            (d > 0).then_some((x, y, d))
        })
        .collect()
}

/// Un pixel de contour : un de ses quatre voisins diffère de lui, dans le rendu complet.
fn de_contour(image: &[u8], (x, y): (u32, u32)) -> bool {
    let px = |x: u32, y: u32| &image[((y * TAILLE.0 + x) * 4) as usize..][..4];
    let ici = px(x, y);
    let voisins = [(-1, 0), (1, 0), (0, -1), (0, 1)]
        .into_iter()
        .filter_map(|(dx, dy)| {
            let (vx, vy) = (x as i64 + dx, y as i64 + dy);
            let dedans =
                (0..i64::from(TAILLE.0)).contains(&vx) && (0..i64::from(TAILLE.1)).contains(&vy);
            dedans.then(|| px(vx as u32, vy as u32))
        });
    voisins.into_iter().any(|v| v != ici)
}

/// **L'image décalée ne diffère du rendu complet que sur des pixels de contour, d'au plus un
/// sous-échantillon, et sur au plus les pixels mesurés** — sur des pas où le rendu complet
/// lui-même change (fiche 282). Une bande oubliée, un nœud décalé d'un pixel la font tomber.
#[test]
fn test_bug_53_l_image_decalee_ne_differe_que_d_un_sous_echantillon_sur_les_contours() {
    let mut app = un_tableau_a_defiler();
    for (dx, dy) in [(25.0, -35.0), (10.0, -20.0), (-7.0, 12.0)] {
        app.handle_pan_move(dx, dy);
        app.bouger_la_camera(TAILLE.0, TAILLE.1);
        let decalee = peindre_par_regions(&mut app, "défiler");
        app.tout_repeindre();
        app.peindre_ce_qui_a_change(TAILLE, false);
        let complete = app.pixmap.as_ref().expect("une image").data().to_vec();
        let e = ecarts(&decalee, &complete);
        let pire = e.iter().map(|&(_, _, d)| d).max().unwrap_or(0);
        assert!(pire <= UN_SOUS_ECHANTILLON, "({dx}, {dy}) : {pire} niveaux");
        assert!(
            e.len() <= PIXELS_DE_CONTOUR_MESURES,
            "({dx}, {dy}) : {} pixels",
            e.len()
        );
        for &(x, y, _) in &e {
            assert!(
                de_contour(&complete, (x, y)),
                "({x}, {y}) n'est pas un contour"
            );
        }
    }
}

/// **Le premier choix après un lancement a ses gestes tout de suite, dans la neuve** (fiche 744) : une image par régions gardait sous lui
/// l'ancienne barre, jusqu'à la première image entière.
#[test]
fn regions_744_le_premier_choix_a_les_gestes_de_la_neuve() {
    let mut app = application((300.0, 200.0));
    app.store.clear_selection();
    app.basculer_l_interface();
    app.ui.current_toast = None;
    for _ in 0..3 {
        app.une_image_sans_fenetre(TAILLE);
    }
    app.peindre_ce_qui_a_change(TAILLE, false);
    app.store.select_annotation("m".into(), false);
    app.sonder();
    let par_regions = peindre_par_regions(&mut app, "le premier choix");
    assert!(app.ui.neuve.as_ref().is_some_and(|n| n.choisi));
    assert_eq!(comparer(&mut app, &par_regions), None);
}

/// **Le système redit la taille de la fenêtre**, comme Android à l'ouverture, et rien n'a changé : l'image reste là (🐞 713).
#[test]
fn bug_713_une_taille_redite_ne_noircit_pas_l_ecran() {
    for taille in [TAILLE, (TAILLE.0 - 80, TAILLE.1)] {
        let mut app = application((100.0, 120.0));
        app.une_image_sans_fenetre(TAILLE);
        // La sonde retient la chrome : l'image suivante se contenterait de ce qui a changé.
        app.sonder();
        app.peindre_ce_qui_a_change(TAILLE, false);
        app.fenetre_retaillee(taille);
        let ne = app.faire_naitre_le_tampon(taille);
        assert_eq!(ne, taille != TAILLE);
        app.peindre_ce_qui_a_change(taille, ne);
        let vue = app.pixmap.as_ref().expect("une image").data().to_vec();
        app.tout_repeindre();
        app.peindre_ce_qui_a_change(taille, false);
        let complete = app.pixmap.as_ref().expect("une image");
        assert_eq!(vue.len(), complete.data().len(), "{taille:?}");
        assert!(vue == complete.data(), "{taille:?} : l'écran a noirci");
    }
}
