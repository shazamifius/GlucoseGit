//! L'aimant de l'application : ce que l'écran montre, et les voisines seulement (SNAP-4).
//!
//! Chaque épreuve joue la même scène deux fois, et un seul changement — la caméra, ce qu'on
//! emporte, le focus — sépare l'aimant qui tire de celui qui ne tire pas.

use crate::app::GlucoseApp;
use glucose_core::smart_align::{snap_move_sur, AlignRect};
use glucose_core::types::{Annotation, BoardImage, Viewport};
use std::collections::HashSet;

/// Un tableau vide, l'origine du monde au coin haut-gauche du canevas, à l'échelle `e`.
fn app(e: f64) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    regarder(&mut app, e);
    app
}

fn regarder(app: &mut GlucoseApp, e: f64) {
    let b = app.store.project.active_board_id.clone();
    let bandeau = f64::from(app.ui.header_height());
    app.store.set_viewport(
        &b,
        Viewport {
            x: 0.0,
            y: bandeau,
            scale: e,
        },
    );
}

/// Une photo de 100 × 100 dont le coin haut-gauche est en `(x, y)`.
fn photo(app: &mut GlucoseApp, id: &str, (x, y): (f64, f64)) {
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_image(&b, BoardImage::new(id, x + 50.0, y + 50.0, 100.0, 100.0));
}

/// De combien l'aimant tire `rect`, sans ce que le geste emporte (`exclus`).
fn tire(app: &mut GlucoseApp, rect: AlignRect, exclus: &[&str]) -> (f64, f64) {
    let exclus: HashSet<String> = exclus.iter().map(|s| s.to_string()).collect();
    let lignes = app.lignes_d_aimant(rect, &exclus);
    let snap = snap_move_sur(rect, &lignes, app.options_d_aimant());
    (snap.dx, snap.dy)
}

/// **Ce que l'écran ne montre pas n'aimante pas** : une photo alignée à trois unités, loin sous
/// l'écran. Dézoomé, elle entre à l'écran — et tire.
#[test]
fn test_snap_4_ce_que_l_ecran_ne_montre_pas_n_aimante_pas() {
    let mut app = app(1.0);
    photo(&mut app, "loin", (0.0, 5000.0));
    let rect = AlignRect::new(3.0, 100.0, 100.0, 100.0);
    assert_eq!(tire(&mut app, rect, &[]), (0.0, 0.0), "hors de l'écran");
    regarder(&mut app, 0.1);
    assert_eq!(tire(&mut app, rect, &[]), (-3.0, 0.0), "à l'écran");
}

/// **Ce qui est derrière la voisine n'aimante pas** : sous `rect`, une voisine qui n'est pas
/// alignée, et derrière elle une photo qui l'est. Quand le geste emporte la voisine, celle de
/// derrière devient la voisine — et tire.
#[test]
fn test_snap_4_ce_qui_est_derriere_la_voisine_n_aimante_pas() {
    let mut app = app(1.0);
    photo(&mut app, "voisine", (40.0, 250.0));
    photo(&mut app, "derriere", (0.0, 450.0));
    let rect = AlignRect::new(3.0, 100.0, 100.0, 100.0);
    assert_eq!(
        tire(&mut app, rect, &[]),
        (0.0, 0.0),
        "cachée par la voisine"
    );
    assert_eq!(
        tire(&mut app, rect, &["voisine"]),
        (-3.0, 0.0),
        "la voisine emportée, celle de derrière tire"
    );
}

/// **Ce que le focus cache n'aimante pas** (MEMB-2) : dans la membrane `M`, `rect` a pour
/// voisine de droite une photo hors de `M`, alignée à trois unités. En focus sur `M`, elle ne
/// se voit plus — et ne tire plus.
#[test]
fn test_snap_4_ce_que_le_focus_cache_n_aimante_pas() {
    let mut app = app(1.0);
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, Annotation::membrane("M", 0.0, 0.0, 1000.0, 600.0));
    photo(&mut app, "dehors", (1100.0, 100.0));
    let rect = AlignRect::new(100.0, 103.0, 100.0, 100.0);
    assert_eq!(tire(&mut app, rect, &[]), (0.0, -3.0), "hors focus");
    app.renderer.regler_le_focus(&app.store, Some("M"));
    assert!(!app.renderer.focus.laisse_voir("dehors"));
    assert_eq!(tire(&mut app, rect, &[]), (0.0, 0.0), "en focus sur M");
}

/// La membrane `N` et une photo dedans, à trois unités de l'alignement de ce qu'on glisse.
fn membrane_et_sa_photo(app: &mut GlucoseApp) {
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, Annotation::membrane("N", 400.0, 0.0, 500.0, 600.0));
    photo(app, "dedans", (700.0, 200.0));
    let dedans = app.store.active_board().and_then(|b| b.image("dedans"));
    assert_eq!(dedans.and_then(|i| i.membrane_id.as_deref()), Some("N"));
}

/// **Ce qu'une autre membrane contient n'aimante pas** (SNAP-5) : `rect` mord sur `N`, son centre dehors, et rien
/// ne le tire ; son centre dedans, il y serait rangé, et la même photo le tire — même s'il dépasse de `N`.
#[test]
fn test_snap_5_ce_qu_une_autre_membrane_contient_n_aimante_pas() {
    let mut app = app(1.0);
    membrane_et_sa_photo(&mut app);
    let dehors = AlignRect::new(220.0, 203.0, 300.0, 320.0);
    assert_eq!(tire(&mut app, dehors, &[]), (0.0, 0.0), "son centre dehors");
    let plus_bas = AlignRect::new(703.0, 500.0, 100.0, 240.0);
    assert_eq!(
        tire(&mut app, plus_bas, &[]),
        (0.0, 0.0),
        "son centre sous N"
    );
    let a_cheval = AlignRect::new(270.0, 203.0, 300.0, 320.0);
    assert_eq!(tire(&mut app, a_cheval, &[]), (0.0, -3.0), "dedans");
}

/// En focus sur `N`, ce qu'elle contient s'aligne toujours entre soi.
#[test]
fn test_snap_5_en_focus_les_soeurs_aimantent() {
    let mut app = app(1.0);
    membrane_et_sa_photo(&mut app);
    app.renderer.regler_le_focus(&app.store, Some("N"));
    let rect = AlignRect::new(450.0, 203.0, 90.0, 70.0);
    assert_eq!(tire(&mut app, rect, &[]), (0.0, -3.0));
}

/// **Une membrane pleine, prise par la main et menée sur une autre** : seule l'autre l'aimante, jamais ce qu'elles
/// portent (sa note `text-316`).
#[test]
fn test_snap_5_une_membrane_pleine_s_aligne_sur_l_autre_seule() {
    let mut app = app(1.0);
    membrane_et_sa_photo(&mut app);
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, Annotation::membrane("M", 0.0, 0.0, 300.0, 320.0));
    photo(&mut app, "a-elle", (30.0, 40.0));
    app.renderer.sync_spatial_index(&app.store);
    prendre(&mut app, "M");
    assert_eq!(
        mener(&mut app, (220.0, 203.0)),
        (220.0, 203.0),
        "la photo de N"
    );
    assert_eq!(
        mener(&mut app, (103.0, 203.0)),
        (100.0, 203.0),
        "le bord de N"
    );
}

/// Un texte de vingt lignes dans une boîte enregistrée de 48 de haut : il en montre bien plus.
fn long(app: &mut GlucoseApp, id: &str, (x, y): (f64, f64)) {
    let b = app.store.project.active_board_id.clone();
    let corps: Vec<String> = (1..=20).map(|i| format!("ligne {i}")).collect();
    let mut t = Annotation::text(id, x, y, corps.join("\n\n"));
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(240.0), Some(48.0));
    }
    app.store.add_annotation(&b, t);
    app.renderer.sync_spatial_index(&app.store);
}

/// Le bas que montre un texte, posé là où il est.
fn bas_montre(app: &GlucoseApp, id: &str) -> f64 {
    use glucose_core::arrow::Noeuds;
    let board = app.store.active_board().expect("un tableau");
    let boite = app.renderer.noeuds_du_rendu(board).boite(id);
    boite.expect("le texte").bottom()
}

/// Prend le texte `id` comme la main le prend, au point `(0, 0)` du monde.
fn prendre(app: &mut GlucoseApp, id: &str) {
    app.ui.smart_align = true;
    app.store.select_annotation(id.into(), false);
    app.init_item_drag(0.0, 0.0);
}

/// Mène la main en `(x, y)` du monde, et rend le déplacement que le lâcher donnerait. Chaque pas est
/// celui d'une main neuve : ce qu'elle a refusé avant ne compte pas, ni la vitesse de la machine.
fn mener(app: &mut GlucoseApp, (x, y): (f64, f64)) -> (f64, f64) {
    let (sx, sy) = app.store.viewport().vers_l_ecran((x, y));
    app.glisser.propose = Default::default();
    app.handle_item_drag_move(sx, sy);
    let brut = app.glisser.applique;
    let pixel = 1.0 / app.store.viewport().scale;
    assert!(
        (brut.0 - x).abs() < pixel && (brut.1 - y).abs() < pixel,
        "ce qu'on tient suit la main, au pixel près : {brut:?}"
    );
    let (la_x, la_y) = app.glisser.propose.au_lacher(None);
    (la_x.unwrap_or(brut.0), la_y.unwrap_or(brut.1))
}

/// **Une voisine s'aligne sur le bas qu'on voit** (🐞 201) : le bas d'une photo, à trois unités du bas
/// que montre un texte plus long que sa boîte, y est tiré ; au bas de la boîte enregistrée, rien.
#[test]
fn bug_201_l_aimant_lit_le_bas_qu_un_texte_montre() {
    let mut app = app(0.5);
    long(&mut app, "t", (0.0, 0.0));
    let bas = bas_montre(&app, "t");
    assert!(bas > 300.0, "le cas n'est pas exercé : {bas}");
    let (_, dy) = tire(
        &mut app,
        AlignRect::new(300.0, 20.0, 100.0, bas - 17.0),
        &[],
    );
    assert!((dy + 3.0).abs() < 1e-6, "tiré de {dy}");
    let sous_l_enregistree = AlignRect::new(300.0, 51.0, 100.0, 200.0);
    assert_eq!(tire(&mut app, sous_l_enregistree, &[]).1, 0.0);
}

/// **Le texte qu'on glisse s'aligne par le bas qu'on voit**, et l'aimant s'éteint loin de là.
#[test]
fn bug_201_le_texte_glisse_s_aligne_par_le_bas_qu_il_montre() {
    let mut app = app(0.5);
    long(&mut app, "t", (0.0, 0.0));
    let bas = bas_montre(&app, "t");
    photo(&mut app, "p", (300.0, bas + 40.0 - 100.0));
    prendre(&mut app, "t");
    let (_, dy) = mener(&mut app, (0.0, 36.0));
    assert!(
        (dy - 40.0).abs() < 1e-6,
        "son bas au bas de la photo : {dy}"
    );
    assert_eq!(mener(&mut app, (0.0, 100.0)).1, 100.0, "loin de là, rien");
    mener(&mut app, (0.0, 36.0));
    app.finish_item_drag();
    assert!((bas_montre(&app, "t") - (bas + 40.0)).abs() < 1e-6);
}

/// **Près d'un mur, rien n'oscille** : la hauteur du texte change à chaque place. La main immobile, deux
/// images de suite posent le texte au même endroit ; revenue au même point par un autre chemin, aussi.
/// Et ce que l'aimant tient est son haut, le seul bord qui reste où il l'a mis.
#[test]
fn bug_201_pres_d_un_mur_l_aimant_ne_tient_que_le_haut() {
    let mut app = app(0.5);
    long(&mut app, "t", (400.0, 0.0));
    let b = app.store.project.active_board_id.clone();
    let mut mur = BoardImage::new("mur", 520.0, 550.0, 400.0, 100.0);
    mur.locked = true;
    app.store.add_image(&b, mur);
    // Son haut, à portée de ce que la main propose.
    photo(&mut app, "haut", (900.0, 64.0));
    app.renderer.sync_spatial_index(&app.store);
    let plafond = bas_montre(&app, "t");
    assert!(
        (400.0..500.0).contains(&plafond),
        "le mur l'arrête : {plafond}"
    );
    // Son bas, que le mur tient, à trois unités du milieu d'une autre photo : l'aimant ne doit pas l'y
    // mener, il n'y serait plus une fois le texte déplacé.
    photo(&mut app, "bas", (100.0, plafond + 3.0 - 50.0));
    app.renderer.sync_spatial_index(&app.store);
    prendre(&mut app, "t");
    let mut places = Vec::new();
    for y in 20..120 {
        let un = mener(&mut app, (0.0, f64::from(y)));
        assert_eq!(
            mener(&mut app, (0.0, f64::from(y))),
            un,
            "la main immobile, y = {y}"
        );
        places.push(un);
        let tenu = app.active_guides.y.is_some();
        let sur_une_ligne = [64.0, 114.0, 164.0].iter().any(|l| (un.1 - l).abs() < 1e-6);
        assert!(
            !tenu || sur_une_ligne,
            "tenu ailleurs que par son haut : {un:?}"
        );
    }
    assert!(
        places.iter().any(|p| (p.1 - 64.0).abs() < 1e-6),
        "son haut s'aligne"
    );
    for (k, y) in (20..120).enumerate().rev() {
        assert_eq!(
            mener(&mut app, (0.0, f64::from(y))),
            places[k],
            "au retour, y = {y}"
        );
    }
}

/// **Sorti de sous un mur, le texte s'aligne par le bas qu'il montre là**, dès la première image : sa
/// hauteur est celle de la place où la main le tient, pas celle de l'appui ni celle de l'image d'avant.
#[test]
fn bug_201_loin_du_mur_l_aimant_lit_la_hauteur_d_ici() {
    let mut app = app(0.5);
    long(&mut app, "t", (0.0, 0.0));
    let libre = bas_montre(&app, "t");
    let b = app.store.project.active_board_id.clone();
    let mut mur = BoardImage::new("mur", 120.0, 330.0, 400.0, 100.0);
    mur.locked = true;
    app.store.add_image(&b, mur);
    photo(&mut app, "p", (800.0, libre + 3.0 - 100.0));
    app.renderer.sync_spatial_index(&app.store);
    assert!(bas_montre(&app, "t") < libre - 100.0, "le mur l'arrête");
    prendre(&mut app, "t");
    let (_, dy) = mener(&mut app, (400.0, 0.0));
    assert!((dy - 3.0).abs() < 1e-6, "son bas au bas de la photo : {dy}");
    app.finish_item_drag();
    assert!((bas_montre(&app, "t") - (libre + 3.0)).abs() < 1e-6);
}

/// **Le bas d'un long texte aimante aussi un court** (🐞 215) : glissé à la hauteur de la seule partie qui
/// dépasse, loin sous la boîte enregistrée, le court se tire au bas qu'on voit.
#[test]
fn bug_215_un_court_s_aligne_au_bas_d_un_long() {
    let mut app = app(0.3);
    // Le bas montré tombe dans la cellule de l'index d'après celle de la boîte enregistrée.
    long(&mut app, "t", (0.0, 700.0));
    let bas = bas_montre(&app, "t");
    assert!(bas > 1100.0, "le cas n'est pas exercé : {bas}");
    let court = AlignRect::new(300.0, bas - 43.0, 100.0, 40.0);
    let (_, dy) = tire(&mut app, court, &[]);
    assert!((dy - 3.0).abs() < 1e-6, "tiré de {dy}");
}
