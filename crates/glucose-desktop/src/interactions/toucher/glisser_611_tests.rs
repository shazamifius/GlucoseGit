//! **Un doigt qui glisse déplace la vue** (🐞 611) : « impossible de naviguer sans bouger le tableau n'importe comment ». Toucher
//! choisit ; seul ce qui est choisi suit le doigt.

use super::tests::{app, doigt};
use super::*;
use crate::ui::ActiveTool;
use glucose_core::types::{Annotation, Board, BoardImage, CanvasFolder};

const ECRAN: (u32, u32) = (1_280, 720);

/// Un nœud, et où le toucher, à l'écran.
type Endroit = (&'static str, (f64, f64));

/// Un de chaque sorte.
fn un_de_chaque() -> (GlucoseApp, Vec<Endroit>) {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    let s = &mut app.store;
    s.add_annotation(
        &b,
        Annotation::text("texte", -300.0, -100.0, "un texte assez long"),
    );
    s.add_annotation(&b, Annotation::sticky("note", 0.0, -130.0, "une note"));
    s.add_annotation(&b, Annotation::arrow("fleche", 250.0, -60.0, 500.0, -60.0));
    s.add_annotation(
        &b,
        Annotation::membrane("groupe", -300.0, 100.0, 300.0, 200.0),
    );
    s.add_image(&b, BoardImage::new("photo", 150.0, 200.0, 100.0, 100.0));
    let mut dossier = CanvasFolder::new("dossier", "Dossier", "");
    (dossier.x, dossier.y, dossier.width, dossier.height) = (350.0, 100.0, 200.0, 150.0);
    s.create_folder(&b, dossier);
    s.clear_selection();
    app.ui.current_toast = None;
    app.une_image_sans_fenetre(ECRAN);
    let ou = [
        ("texte", (-280.0, -85.0)),
        ("note", (60.0, -70.0)),
        ("fleche", (320.0, -60.0)),
        ("groupe", (-150.0, 101.0)),
        ("photo", (150.0, 200.0)),
        ("dossier", (450.0, 200.0)),
    ];
    let vp = app.store.viewport();
    (app, ou.map(|(id, p)| (id, vp.vers_l_ecran(p))).to_vec())
}

/// Tout ce qui porte une place ; la caméra n'en est pas.
fn places(app: &GlucoseApp) -> Vec<Board> {
    let mut la = app.store.project.boards.clone();
    for b in &mut la {
        b.viewport = glucose_core::types::Viewport {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        };
    }
    la
}

fn glisser(app: &mut GlucoseApp, de: (f64, f64), (dx, dy): (f64, f64)) {
    doigt(app, 1, TouchPhase::Started, de);
    for k in 1..=4 {
        let part = f64::from(k) / 4.0;
        doigt(
            app,
            1,
            TouchPhase::Moved,
            (de.0 + dx * part, de.1 + dy * part),
        );
    }
    doigt(app, 1, TouchPhase::Ended, (de.0 + dx, de.1 + dy));
}

fn toucher(app: &mut GlucoseApp, ici: (f64, f64)) {
    doigt(app, 1, TouchPhase::Started, ici);
    doigt(app, 1, TouchPhase::Ended, ici);
}

/// Ce que la vue doit encore : elle suit le doigt d'image en image.
fn la_vue_part(app: &mut GlucoseApp, geste: impl FnOnce(&mut GlucoseApp)) -> f64 {
    let avant = app.store.viewport().x;
    geste(app);
    let periode = std::time::Duration::from_micros(4_167);
    app.horloge.accorder(periode);
    let mut t = std::time::Instant::now();
    for _ in 0..20 {
        t += periode;
        app.horloge.presentee(t, true);
        app.bouger_la_camera(ECRAN.0, ECRAN.1);
    }
    app.store.viewport().x - avant
}

#[test]
fn doigt_611_glisser_sur_un_noeud_deplace_la_vue_et_rien_d_autre() {
    for i in 0..6 {
        let (mut app, ou) = un_de_chaque();
        let (id, ici) = ou[i];
        let (avant, pas) = (places(&app), app.store.undo_depth());
        let partie = la_vue_part(&mut app, |app| glisser(app, ici, (80.0, 0.0)));
        assert!(partie > 60.0, "{id} : la vue suit le doigt ({partie})");
        assert!(places(&app) == avant, "{id} a bougé");
        assert_eq!(app.store.undo_depth(), pas, "{id} : rien à annuler");
        assert_eq!(
            app.store.compte_de_la_selection(),
            0,
            "{id} n'est pas choisi"
        );
    }
}

#[test]
fn doigt_611_touche_il_se_choisit_puis_il_suit_le_doigt() {
    for i in 0..6 {
        let (mut app, ou) = un_de_chaque();
        let (id, ici) = ou[i];
        app.ui.smart_align = false;
        toucher(&mut app, ici);
        assert_eq!(app.store.compte_de_la_selection(), 1, "{id} se choisit");
        // Plus tard qu'un double toucher.
        app.last_click = None;
        app.une_image_sans_fenetre(ECRAN);
        let (avant, pas) = (places(&app), app.store.undo_depth());
        glisser(&mut app, ici, (30.0, 40.0));
        assert!(places(&app) != avant, "{id}, choisi, suit le doigt");
        assert_eq!(app.store.undo_depth(), pas + 1, "{id} : un seul geste");
    }
}

/// Choisie, une membrane peut remplir l'écran : son dedans reste au doigt qui se promène.
#[test]
fn doigt_611_une_membrane_choisie_n_enferme_personne() {
    let (mut app, ou) = un_de_chaque();
    let (_, bord) = ou[3];
    toucher(&mut app, bord);
    assert_eq!(app.store.selected_annotation_ids, ["groupe"]);
    let dedans = app.store.viewport().vers_l_ecran((-150.0, 220.0));
    let avant = places(&app);
    let partie = la_vue_part(&mut app, |app| glisser(app, dedans, (80.0, 0.0)));
    assert!(partie > 60.0 && places(&app) == avant, "{partie}");
}

/// De loin aussi, son bord se prend d'un pouce : quarante-huit points de haut, quelle que soit l'échelle.
#[test]
fn doigt_611_de_loin_une_membrane_se_tire_encore_par_son_bord() {
    for echelle in [1.0, 0.3, 0.1] {
        let (mut app, _) = un_de_chaque();
        let b = app.store.project.active_board_id.clone();
        let grande = Annotation::membrane("grande", 2_000.0, 2_000.0, 9_000.0, 6_000.0);
        app.store.add_annotation(&b, grande);
        app.store.clear_selection();
        let mut vue = app.store.viewport();
        vue.scale = echelle;
        (vue.x, vue.y) = (200.0 - 2_000.0 * echelle, 300.0 - 2_000.0 * echelle);
        app.store.set_viewport(&b, vue);
        app.une_image_sans_fenetre(ECRAN);
        for ecart in [-10.0, 20.0] {
            let pouce = (420.0, 300.0 + ecart);
            app.store.clear_selection();
            app.last_click = None;
            toucher(&mut app, pouce);
            assert_eq!(
                app.store.selected_annotation_ids,
                ["grande"],
                "{echelle} {ecart}"
            );
            app.last_click = None;
            let avant = places(&app);
            glisser(&mut app, pouce, (30.0, 40.0));
            assert!(places(&app) != avant, "à {echelle}, {ecart} points du bord");
            assert!(app.executer(crate::commandes::Commande::Annuler));
        }
    }
}

/// Deux glissers vifs du même endroit ne sont pas un double toucher : ni l'écriture, ni le menu du vide.
#[test]
fn doigt_611_deux_glissers_vifs_ne_font_rien_d_autre() {
    let (app, ou) = un_de_chaque();
    let vide = (1_000.0, 600.0);
    drop(app);
    for ici in [ou[0].1, vide] {
        let (mut app, _) = un_de_chaque();
        for _ in 0..2 {
            doigt(&mut app, 1, TouchPhase::Started, ici);
            doigt(&mut app, 1, TouchPhase::Moved, (ici.0 + 40.0, ici.1));
            doigt(&mut app, 1, TouchPhase::Ended, ici);
        }
        assert!(app.editing_session.is_none() && app.ui.context_menu_at.is_none());
        assert_eq!(app.store.compte_de_la_selection(), 0);
    }
}

/// « Plusieurs » suit la même loi : toucher ajoute, glisser sur un nœud qui n'en est pas déplace la vue.
#[test]
fn doigt_611_plusieurs_n_emporte_que_ce_qui_est_choisi() {
    let (mut app, ou) = un_de_chaque();
    app.ui.active_tool = ActiveTool::Plusieurs;
    toucher(&mut app, ou[0].1);
    let avant = places(&app);
    glisser(&mut app, ou[1].1, (60.0, 40.0));
    assert!(places(&app) == avant);
    assert_eq!(app.store.selected_annotation_ids, ["texte"]);
    toucher(&mut app, ou[1].1);
    assert_eq!(app.store.selected_annotation_ids, ["texte", "note"]);
}

/// Le bandeau d'une zone : effleuré en se promenant, il ne se choisit pas, et le glisser suivant ne l'emporte pas. Touché, si.
#[test]
fn doigt_611_le_bandeau_d_une_zone_suit_la_meme_loi() {
    let (mut app, _) = un_de_chaque();
    let b = app.store.project.active_board_id.clone();
    let choix = glucose_core::gabarits::a_choisir(&app.store.project);
    let categories: Vec<&str> = choix[0].categories.iter().map(|c| c.0).collect();
    let quoi = (choix[0].id, categories.as_slice());
    let zones = glucose_core::store::zones::rangee(quoi, (0.0, 1_500.0));
    app.store.poser_les_zones(&b, zones);
    let premiere = app.store.zones(&b).first().expect("une zone");
    let (x, y) = (premiere.x + 30.0, premiere.y + 8.0);
    let mut vue = app.store.viewport();
    (vue.x, vue.y) = (400.0 - x * vue.scale, 300.0 - y * vue.scale);
    let ici = (400.0, 300.0);
    let avant = places(&app);
    for _ in 0..3 {
        app.store.set_viewport(&b, vue);
        glisser(&mut app, ici, (60.0, 40.0));
        assert!(places(&app) == avant, "effleuré, il reste");
    }
    app.store.set_viewport(&b, vue);
    toucher(&mut app, ici);
    glisser(&mut app, ici, (60.0, 40.0));
    assert!(places(&app) != avant, "touché, il suit le doigt");
}

/// **Le singe au doigt** : mille glissers au hasard, rien de choisi. Rend combien de fois la vue a bougé.
fn mille_glissers(app: &mut GlucoseApp) -> usize {
    app.store.clear_selection();
    (app.ui.zones.choisie, app.ui.storyboard.choisie) = (None, None);
    let (mut hasard, mut parties) = (611_u64, 0);
    let mut tirer = |n: u64| {
        hasard = hasard
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (hasard >> 33) % n
    };
    let depart = app.store.viewport();
    for tour in 0..1_000 {
        // La vue revient d'où elle part, à une échelle ou à une autre : le contenu reste sous le doigt.
        let b = app.store.project.active_board_id.clone();
        let mut vue = depart;
        vue.scale *= [1.0, 0.5, 2.0][tour % 3];
        app.store.set_viewport(&b, vue);
        let de = (tirer(1_200) as f64 + 40.0, tirer(600) as f64 + 60.0);
        if app.un_morceau_sous(de) {
            continue;
        }
        let vers = (tirer(300) as f64 - 150.0, tirer(200) as f64 + 20.0);
        let avant = app.store.viewport();
        parties += usize::from(
            la_vue_part(app, |app| glisser(app, de, vers)) != 0.0 || app.store.viewport() != avant,
        );
    }
    parties
}

#[test]
fn doigt_611_mille_glissers_ne_bougent_aucun_noeud() {
    let (mut app, _) = un_de_chaque();
    let b = app.store.project.active_board_id.clone();
    let choix = glucose_core::gabarits::a_choisir(&app.store.project);
    let categories: Vec<&str> = choix[0].categories.iter().map(|c| c.0).collect();
    let quoi = (choix[0].id, categories.as_slice());
    let zones = glucose_core::store::zones::rangee(quoi, (600.0, 300.0));
    app.store.poser_les_zones(&b, zones);
    let (avant, pas) = (places(&app), app.store.undo_depth());
    let parties = mille_glissers(&mut app);
    assert!(
        parties > 800,
        "aveugle : la vue n'a bougé que {parties} fois"
    );
    assert!(places(&app) == avant, "un nœud a bougé");
    assert_eq!(app.store.undo_depth(), pas);
}

/// Le même, sur un vrai document, **en copie** : `GLUCOSE_611=<copie.glucose> cargo test -- --ignored doigt_611_sur_un_vrai`.
#[test]
#[ignore = "demande la copie d'un document"]
fn doigt_611_sur_un_vrai_document() {
    let chemin = std::env::var("GLUCOSE_611").expect("GLUCOSE_611, une copie");
    let mut app = GlucoseApp::new();
    app.open_from(chemin.into());
    app.une_image_sans_fenetre(ECRAN);
    let noeuds = |app: &GlucoseApp| {
        app.store
            .active_board()
            .map_or(0, |b| b.annotations.len() + b.images.len())
    };
    let combien = noeuds(&app);
    assert!(combien > 100, "{combien} nœuds : ce n'est pas lui");
    let (avant, pas) = (places(&app), app.store.undo_depth());
    let parties = mille_glissers(&mut app);
    println!("{combien} nœuds ; la vue a bougé {parties} fois");
    assert!(parties > 500 && places(&app) == avant);
    assert_eq!(app.store.undo_depth(), pas);
}
