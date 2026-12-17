//! **Étirer, c'est pousser, à la souris** (fiche 278, Mary) : la poignée d'une étirée pousse ses
//! voisins pas à pas ; un contenu lâché ou tiré hors de sa boîte l'étire ; un seul `Ctrl+Z`.

use super::tests::{app, drag_by, press_handle, release, render};
use super::Handle;
use crate::app::GlucoseApp;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, MembraneMode};

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = app.store.active_board().expect("un tableau");
    b.annotation(id)
        .and_then(Annotation::rect)
        .expect("une boîte")
}

fn carte(id: &str, (x, y): (f64, f64), (w, h): (f64, f64)) -> Annotation {
    let mut t = Annotation::text(id, x, y, "texte");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(w), Some(h));
    }
    t
}

/// Une étirée « E » (de -100,-100 sur 200 × 200), un contenu, un voisin à sa droite et un autre
/// derrière celui-là (une chaîne).
fn tableau_etire() -> GlucoseApp {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    let mut e = Annotation::membrane("E", -100.0, -100.0, 200.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut e {
        *mode = MembraneMode::Stretched;
    }
    let mut dedans = carte("dedans", (-80.0, -80.0), (100.0, 50.0));
    dedans.set_membrane_id(Some("E".into()));
    for a in [
        e,
        dedans,
        carte("v1", (140.0, -90.0), (80.0, 50.0)),
        carte("v2", (240.0, -90.0), (80.0, 50.0)),
    ] {
        app.store.add_annotation(&b, a);
    }
    app.renderer.sync_spatial_index(&app.store);
    app.store.select_annotation("E".into(), false);
    render(&mut app);
    app
}

/// **La poignée d'une étirée pousse ses voisins, en chaîne**, jamais l'un sur l'autre ; reculer
/// les ramène ; un seul `Ctrl+Z` rend la boîte et les deux voisins.
#[test]
fn etirer_1_la_poignee_pousse_en_chaine_et_un_ctrl_z_rend_tout() {
    let mut app = tableau_etire();
    let (e0, v10, v20) = (boite(&app, "E"), boite(&app, "v1"), boite(&app, "v2"));
    press_handle(&mut app, e0, Handle::Right);
    assert!(app.resize_session.is_some(), "la poignée est prise");
    drag_by(&mut app, 150.0, 0.0, 10);
    let (e, v1, v2) = (boite(&app, "E"), boite(&app, "v1"), boite(&app, "v2"));
    assert!(e.right() > v10.left, "elle a atteint son voisin : {e:?}");
    assert!(v1.left >= e.right(), "v1 est poussé : {e:?} {v1:?}");
    assert!(
        v2.left >= v1.right(),
        "v2 est poussé par v1 : {v1:?} {v2:?}"
    );
    assert!(app.renderer.glissements.ids().any(|i| i == "v1"));
    // (Le pointeur revient à 2 unités du départ : un mouvement nul n'écrit rien.)
    drag_by(&mut app, -148.0, 0.0, 10);
    assert_eq!(boite(&app, "v1"), v10, "reculer ramène v1");
    assert_eq!(boite(&app, "v2"), v20, "…et v2");
    drag_by(&mut app, 148.0, 0.0, 10);
    release(&mut app);
    assert!(app.store.undo());
    assert_eq!(boite(&app, "E"), e0, "un seul Ctrl+Z : la boîte");
    assert_eq!(boite(&app, "v1"), v10, "…v1");
    assert_eq!(boite(&app, "v2"), v20, "…et v2");
}

/// **Une étirée ne reste pas plus petite que son contenu** : tirée trop court, elle reprend la
/// taille de son contenu (plus l'écart) au lâcher, dans le même geste.
#[test]
fn etirer_2_tiree_trop_court_elle_reprend_son_contenu() {
    let mut app = tableau_etire();
    let b = app.store.project.active_board_id.clone();
    app.store
        .set_annotation_rect(&b, "E", Rect::new(-100.0, -100.0, 400.0, 200.0));
    app.store
        .set_annotation_rect(&b, "dedans", Rect::new(-80.0, -80.0, 250.0, 50.0));
    app.renderer.sync_spatial_index(&app.store);
    let e0 = boite(&app, "E");
    press_handle(&mut app, e0, Handle::Right);
    drag_by(&mut app, -230.0, 0.0, 10);
    release(&mut app);
    let (e, c) = (boite(&app, "E"), boite(&app, "dedans"));
    assert!(
        e.right() >= c.right() + 30.0,
        "elle reprend son contenu et son écart : {e:?} {c:?}"
    );
    assert!(app.store.undo());
    assert_eq!(boite(&app, "E"), e0, "un seul Ctrl+Z rend la boîte d'avant");
}

/// **Un contenu lâché à moitié dehors étire l'étirée et la fait pousser** : tiré de 90 unités vers
/// la droite (son centre reste dedans), il dépasse ; au lâcher, la boîte le contient, le voisin
/// s'écarte, et un seul `Ctrl+Z` défait le déplacement, l'étirement et la poussée.
#[test]
fn etirer_3_un_contenu_lache_a_moitie_dehors_etire_et_pousse() {
    use crate::canvas::world_to_screen;
    use winit::dpi::PhysicalPosition;
    use winit::event::MouseButton;
    let mut app = tableau_etire();
    app.store.clear_selection();
    let (e0, c0, v0) = (boite(&app, "E"), boite(&app, "dedans"), boite(&app, "v1"));
    let vp = app.store.viewport();
    let (sx, sy) = world_to_screen(c0.left + 40.0, c0.top + 20.0, &vp);
    let ecran = (1440.0_f32, 900.0_f32);
    // Un premier clic le choisit, puis on le tire.
    app.handle_cursor_moved(PhysicalPosition::new(sx, sy));
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    app.handle_mouse_up(MouseButton::Left);
    app.last_click = None;
    app.handle_mouse_down(MouseButton::Left, ecran.0, ecran.1);
    for i in 1..=9 {
        let x = sx + f64::from(i) * 10.0 * vp.scale;
        app.handle_cursor_moved(PhysicalPosition::new(x, sy));
    }
    app.handle_mouse_up(MouseButton::Left);
    let (e, c, v) = (boite(&app, "E"), boite(&app, "dedans"), boite(&app, "v1"));
    assert_eq!(
        app.store
            .project
            .annotation(&app.store.project.active_board_id, "dedans")
            .and_then(Annotation::membrane_id),
        Some("E"),
        "il est resté dans l'étirée"
    );
    assert!(
        c.right() > e0.right(),
        "il dépasse de l'ancienne boîte : {c:?}"
    );
    assert!(
        e.right() >= c.right() + 30.0,
        "elle le contient : {e:?} {c:?}"
    );
    assert!(v.left >= e.right(), "le voisin s'écarte : {e:?} {v:?}");
    assert!(app.store.undo());
    assert_eq!(boite(&app, "dedans"), c0, "un seul Ctrl+Z : le contenu");
    assert_eq!(boite(&app, "E"), e0, "…la boîte");
    assert_eq!(boite(&app, "v1"), v0, "…et le voisin");
}

/// **Revenir exactement au point d'appui rend la boîte de départ** : le dernier pas, de delta nul,
/// s'écrit comme les autres (il restait au pas d'avant).
#[test]
fn etirer_6_le_retour_exact_au_point_d_appui_rend_la_boite_de_depart() {
    let mut app = tableau_etire();
    let e0 = boite(&app, "E");
    press_handle(&mut app, e0, Handle::Right);
    drag_by(&mut app, 100.0, 0.0, 10);
    assert_ne!(boite(&app, "E"), e0);
    drag_by(&mut app, -100.0, 0.0, 10);
    assert_eq!(
        boite(&app, "E"),
        e0,
        "la boîte de départ, pas le pas d'avant"
    );
    release(&mut app);
}

/// Deux tableaux identiques, la poignée prise de part et d'autre ; `a` reçoit 200 mouvements de la
/// main jusqu'à 150 unités, `b` un seul mouvement vers la même position.
fn deux_tableaux_la_poignee_prise() -> (GlucoseApp, GlucoseApp, (f64, f64)) {
    let (mut a, mut b) = (tableau_etire(), tableau_etire());
    let e0 = boite(&a, "E");
    press_handle(&mut a, e0, Handle::Right);
    press_handle(&mut b, e0, Handle::Right);
    let vp = a.store.viewport();
    let (x0, y0) = a.mouse_pos;
    for i in 1..=200 {
        let t = f64::from(i) / 200.0;
        a.mouvement_de_la_main(winit::dpi::PhysicalPosition::new(
            x0 + 150.0 * t * vp.scale,
            y0,
        ));
    }
    (a, b, (x0 + 150.0 * vp.scale, y0))
}

/// **Une seule poussée par image** (🐞 69) : deux cents mouvements de la main entre deux images ne
/// poussent rien tant que l'image ne vient pas ; à l'image, le résultat est, au bit près, celui d'un
/// seul mouvement vers la dernière position.
#[test]
fn etirer_7_les_mouvements_d_une_image_ne_poussent_qu_une_fois() {
    let (mut a, mut b, (x, y)) = deux_tableaux_la_poignee_prise();
    let e0 = boite(&b, "E");
    assert_eq!(boite(&a, "E"), e0, "rien n'est poussé avant l'image");
    b.handle_cursor_moved(winit::dpi::PhysicalPosition::new(x, y));
    a.vider_le_mouvement();
    for id in ["E", "v1", "v2"] {
        assert_eq!(
            boite(&a, id),
            boite(&b, id),
            "{id} : comme un seul mouvement"
        );
    }
    assert!(
        boite(&a, "v1").left >= boite(&a, "E").right(),
        "et la poussée a eu lieu"
    );
}

/// **Au lâcher, la main est là où elle s'est arrêtée** : le dernier mouvement regroupé s'applique
/// avant de clore le geste (le piège de `etirer_6`), et un seul `Ctrl+Z` rend tout.
#[test]
fn etirer_8_le_lacher_lit_le_dernier_mouvement_regroupe() {
    let (mut a, mut b, (x, y)) = deux_tableaux_la_poignee_prise();
    let (e0, v10) = (boite(&b, "E"), boite(&b, "v1"));
    b.handle_cursor_moved(winit::dpi::PhysicalPosition::new(x, y));
    release(&mut b);
    release(&mut a);
    for id in ["E", "v1", "v2"] {
        assert_eq!(
            boite(&a, id),
            boite(&b, id),
            "{id} : au lâcher, comme un seul mouvement"
        );
    }
    assert!(app_annule(&mut a), "un seul Ctrl+Z");
    assert_eq!((boite(&a, "E"), boite(&a, "v1")), (e0, v10));
}

fn app_annule(app: &mut GlucoseApp) -> bool {
    app.store.undo()
}

/// Remplit le tableau actif du **document dense** (🐞 69) : une étirée « E » avec un contenu, un
/// mur de 6 000 cartes contre son bord, 20 000 au loin.
fn remplir_le_dense(app: &mut GlucoseApp) {
    let mut e = Annotation::membrane("E", -100.0, -100.0, 200.0, 200.0);
    if let Annotation::Membrane { mode, .. } = &mut e {
        *mode = MembraneMode::Stretched;
    }
    let mut dedans = carte("dedans", (-80.0, -80.0), (100.0, 50.0));
    dedans.set_membrane_id(Some("E".into()));
    let mut toutes = vec![e, dedans];
    for i in 0..6000 {
        let (x, y) = (
            140.0 + f64::from(i % 100) * 70.0,
            -100.0 + f64::from(i / 100) * 50.0,
        );
        toutes.push(carte(&format!("m{i}"), (x, y), (60.0, 40.0)));
    }
    for i in 0..20_000 {
        let (x, y) = (
            f64::from(i % 200) * 80.0,
            5000.0 + f64::from(i / 200) * 60.0,
        );
        toutes.push(carte(&format!("loin{i}"), (x, y), (60.0, 40.0)));
    }
    // D'un coup : une à une, chaque ajout relit le tableau, et le dense prenait 100 s (🐞 165).
    if let Some(board) = app.store.active_board_mut() {
        board.annotations.extend(toutes);
    }
}

/// **Le document dense du pilote** : non gardé, il écrit le fichier `GLUCOSE_DENSE_SORTIE` ;
/// `GLUCOSE_DENSE_SORTIE=/chemin cargo test … fabrique_le_document_dense -- --ignored`. Le pilote
/// l'enregistre en place : toujours le rejouer sur une copie.
#[test]
#[ignore = "fabrique un document pour le pilote"]
fn fabrique_le_document_dense() {
    let Some(sortie) = std::env::var_os("GLUCOSE_DENSE_SORTIE") else {
        return;
    };
    let mut app = app();
    remplir_le_dense(&mut app);
    app.consigner();
    app.save_to(std::path::PathBuf::from(sortie));
}

/// **Le banc de la poignée de E dans le dense** (fiche 299 point 1) : la poignée droite de E tirée sur
/// 600 unités en 300 mouvements, chacun poussant les 6 000 cartes du mur ; le temps de chaque
/// poussée (`vider_le_mouvement`) et de chaque image. Sans caméra ni pilote : rien à rater. Non
/// gardé (un temps dépend de la machine) : `bash outils/borne.sh nix develop -c cargo test --release
/// -p glucose-desktop --lib banc_dense -- --ignored --nocapture`.
#[test]
#[ignore = "mesure un temps : sensible à la charge de la machine"]
fn banc_dense_la_poignee_de_e_pousse_le_mur() {
    let mut app = app();
    remplir_le_dense(&mut app);
    app.renderer.sync_spatial_index(&app.store);
    app.store.select_annotation("E".into(), false);
    render(&mut app);
    let e0 = boite(&app, "E");
    press_handle(&mut app, e0, Handle::Right);
    assert!(app.resize_session.is_some(), "la poignée est prise");
    let vp = app.store.viewport();
    let (x0, y0) = app.mouse_pos;
    let (mut pousse, mut image) = (Vec::new(), Vec::new());
    for i in 1..=300 {
        let x = x0 + 600.0 * (f64::from(i) / 300.0) * vp.scale;
        let t = std::time::Instant::now();
        app.mouvement_de_la_main(winit::dpi::PhysicalPosition::new(x, y0));
        app.vider_le_mouvement();
        pousse.push(t.elapsed().as_secs_f64() * 1e3);
        let t = std::time::Instant::now();
        render(&mut app);
        image.push(t.elapsed().as_secs_f64() * 1e3);
    }
    release(&mut app);
    assert!(boite(&app, "E").right() > e0.right() + 500.0, "E a grandi");
    for (nom, mut v) in [("poussée", pousse), ("image", image)] {
        v.sort_by(f64::total_cmp);
        println!(
            "banc dense — {nom} : médiane {:.2} ms, p99 {:.2} ms, max {:.2} ms",
            v[v.len() / 2],
            v[v.len() * 99 / 100],
            v[v.len() - 1]
        );
    }
}

/// **Toute boîte qui grandit pousse** (🐞 77, 10/12) : un TEXTE dont on tire la poignée droite sur
/// dix-huit voisins (trois rangées de six, serrées) les pousse tous — aucun ne finit dans sa boîte
/// (ce que Glucose refuse partout ailleurs), chacun glisse devant le bord, reculer les ramène, et un
/// seul `Ctrl+Z` rend tout. Sabotage attendu : ne pas pousser un nœud qui n'est pas une étirée
/// (l'ancien `else`) laisse les voisins dans la boîte du texte — l'épreuve tombe.
#[test]
fn etirer_9_un_texte_etire_pousse_dix_huit_voisins_et_un_ctrl_z_rend_tout() {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, carte("T", (0.0, 0.0), (60.0, 180.0)));
    let mut ids = Vec::new();
    for (rang, y) in [0.0, 60.0, 120.0].into_iter().enumerate() {
        for k in 0..6 {
            let id = format!("v{rang}-{k}");
            let x = 70.0 + 70.0 * f64::from(k);
            app.store
                .add_annotation(&b, carte(&id, (x, y), (60.0, 50.0)));
            ids.push(id);
        }
    }
    app.renderer.sync_spatial_index(&app.store);
    app.store.select_annotation("T".into(), false);
    render(&mut app);
    let (t0, avant): (Rect, Vec<Rect>) = (
        boite(&app, "T"),
        ids.iter().map(|i| boite(&app, i)).collect(),
    );
    press_handle(&mut app, t0, Handle::Right);
    assert!(app.resize_session.is_some(), "la poignée est prise");
    drag_by(&mut app, 200.0, 0.0, 10);
    let t = boite(&app, "T");
    assert!(
        t.right() > avant[0].left,
        "le texte a atteint ses voisins : {t:?}"
    );
    for (id, b0) in ids.iter().zip(&avant) {
        let v = boite(&app, id);
        assert!(
            v.left >= t.right(),
            "{id} est poussé devant le bord : {t:?} {v:?}"
        );
        assert!(v.left > b0.left, "{id} a bougé");
    }
    assert!(app.renderer.glissements.ids().any(|i| i == "v0-0"));
    release(&mut app);
    assert!(app.store.undo());
    assert_eq!(boite(&app, "T"), t0, "un seul Ctrl+Z : le texte");
    for (id, b0) in ids.iter().zip(&avant) {
        assert_eq!(boite(&app, id), *b0, "…et {id}");
    }
}

/// **🐞 165 : le retard de la main, sur le document dense** — la poignée de E tirée de 200
/// mouvements entre deux images, comme une souris de jeu. Regroupés (🐞 69), l'image suivante les
/// lit presque aussitôt ; poussés un à un, comme sans le regroupement, la main attend toute la
/// salve : le retard monte (la 1,3 s mesurée au pilote, fiche 396 § 7).
#[test]
fn etirer_10_le_retard_de_la_main_monte_sans_le_regroupement() {
    let salve = |regroupe: bool| {
        let mut app = app();
        remplir_le_dense(&mut app);
        app.renderer.sync_spatial_index(&app.store);
        app.store.select_annotation("E".into(), false);
        render(&mut app);
        let e0 = boite(&app, "E");
        press_handle(&mut app, e0, Handle::Right);
        let ((x0, y0), k) = (app.mouse_pos, app.store.viewport().scale);
        app.prendre_l_echeance();
        assert_eq!(app.retard_de_la_main(), None, "une image vient de passer");
        for i in 1..=200 {
            let p = winit::dpi::PhysicalPosition::new(x0 + f64::from(i) * k, y0);
            if regroupe {
                app.mouvement_de_la_main(p);
            } else {
                app.handle_cursor_moved(p);
            }
        }
        // L'image commence : elle lit depuis quand la main l'attend, puis ses mouvements.
        app.redraw();
        (app.chronique.retard_de_l_image).expect("la main attendait une image")
    };
    let (avec, sans) = (salve(true), salve(false));
    assert!(
        sans > avec.saturating_mul(10),
        "regroupés : {avec} µs ; un à un : {sans} µs — le retard doit monter"
    );
}
