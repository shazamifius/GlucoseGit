//! 🐞 594 — « Plusieurs », touché au doigt dans la neuve, à la taille d'un téléphone.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::ui::neuve::rangee;
use crate::ui::ActiveTool;
use glucose_core::types::{Annotation, BoardImage};
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, MouseButton, Touch, TouchPhase};

const ECRAN: (f32, f32) = (1_440.0, 900.0);

/// Trois textes, une membrane, une petite photo, sur un écran de 480 points de large.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    if let Some(t) = app.store.active_board_mut() {
        t.annotations.clear();
        t.images.clear();
        t.folders.clear();
        (t.viewport.x, t.viewport.y, t.viewport.scale) = (0.0, 0.0, 1.0);
    }
    for (id, x) in [("a", 100.0), ("b", 500.0), ("c", 900.0)] {
        let mut texte = Annotation::text(id, x, 150.0, id);
        if let Annotation::Text { width, height, .. } = &mut texte {
            (*width, *height) = (Some(300.0), Some(120.0));
        }
        app.store.add_annotation(&b, texte);
    }
    let membrane = Annotation::membrane("m", 100.0, 330.0, 700.0, 200.0);
    app.store.add_annotation(&b, membrane);
    // Une photo se pose par son milieu ; son coin, qu'on touche plus bas, est sous une poignée dès qu'elle est seule choisie.
    let photo = BoardImage::new("i", 1_000.0, 400.0, 120.0, 120.0);
    app.store.add_image(&b, photo);
    app.store.clear_selection();
    app.basculer_l_interface();
    app.ui.scale_factor = 3.0;
    app.ui.current_toast = None;
    image(&mut app);
    app
}

/// Là où le vide est vraiment vide, et le milieu de chaque nœud.
const VIDE: (f64, f64) = (1_250.0, 480.0);
const DEDANS: (f64, f64) = (450.0, 430.0);
const A: (f64, f64) = (250.0, 210.0);
const B: (f64, f64) = (650.0, 210.0);
const C: (f64, f64) = (1_050.0, 210.0);

fn image(app: &mut GlucoseApp) {
    let typo = &app.renderer.typography;
    crate::ui::neuve::decider(&mut app.ui, typo, &app.store, ECRAN);
    app.suivre_l_interface_neuve();
    app.ui.tenir_le_message();
}

fn doigt(app: &mut GlucoseApp, id: u64, phase: TouchPhase, (x, y): (f64, f64)) {
    app.toucher(&Touch {
        device_id: DeviceId::dummy(),
        phase,
        location: PhysicalPosition::new(x, y),
        force: None,
        id,
    });
    image(app);
}

fn toucher(app: &mut GlucoseApp, ici: (f64, f64)) {
    doigt(app, 1, TouchPhase::Started, ici);
    doigt(app, 1, TouchPhase::Ended, ici);
}

fn glisser(app: &mut GlucoseApp, de: (f64, f64), a: (f64, f64)) {
    doigt(app, 1, TouchPhase::Started, de);
    let milieu = ((de.0 + a.0) / 2.0, (de.1 + a.1) / 2.0);
    doigt(app, 1, TouchPhase::Moved, milieu);
    doigt(app, 1, TouchPhase::Moved, a);
    doigt(app, 1, TouchPhase::Ended, a);
}

fn tenir(app: &mut GlucoseApp, ici: (f64, f64)) {
    doigt(app, 1, TouchPhase::Started, ici);
    let appui = app.toucher.appui.as_mut().expect("un doigt posé");
    appui.echeance = std::time::Instant::now();
    assert_eq!(app.attente_de_l_appui(), Some(0), "elle relit les doigts");
    assert_eq!(app.attente_de_l_appui(), None, "l'appui a pris");
}

/// Le bouton, s'il se montre : où il est, et s'il est allumé.
fn bouton(app: &GlucoseApp) -> Option<((f64, f64), bool)> {
    let r = rangee::placer(&app.store, &app.ui, &app.renderer.typography, ECRAN)?;
    let c = r.cases.iter().find(|c| c.mot == "Plusieurs")?;
    let (x, y, w, h) = c.boite;
    let milieu = (f64::from(x + w / 2.0), f64::from(y + h / 2.0));
    Some((milieu, c.active))
}

fn toucher_le_bouton(app: &mut GlucoseApp) {
    let (ou, _) = bouton(app).expect("« Plusieurs » se montre");
    toucher(app, ou);
}

fn choisis(app: &GlucoseApp) -> Vec<String> {
    let mut la = app.store.selected_annotation_ids.to_vec();
    la.extend(app.store.selected_image_ids.iter().cloned());
    la.sort();
    la
}

fn place(app: &GlucoseApp, id: &str) -> (f64, f64) {
    let b = app.store.active_board().expect("un tableau");
    let r = b.annotation(id).and_then(Annotation::rect).expect(id);
    (r.left, r.top)
}

/// Un texte choisi, et « Plusieurs » allumé.
fn allume() -> GlucoseApp {
    let mut app = app();
    assert_eq!(bouton(&app), None, "rien de choisi, rien à ajouter");
    toucher(&mut app, A);
    assert_eq!(choisis(&app), ["a"]);
    assert!(!bouton(&app).expect("il se montre").1, "éteint");
    toucher_le_bouton(&mut app);
    assert!(bouton(&app).expect("il reste").1, "allumé, il se voit");
    app
}

#[test]
fn bug_594_trois_choisis_un_retire_deplaces_ensemble_puis_annules() {
    let mut app = allume();
    let dit = app.ui.current_toast.as_ref().map(|t| t.message.clone());
    assert_eq!(dit.as_deref(), Some("Touche chaque bloc à choisir"));
    toucher(&mut app, B);
    toucher(&mut app, C);
    assert_eq!(choisis(&app), ["a", "b", "c"]);
    toucher(&mut app, B);
    assert_eq!(
        choisis(&app),
        ["a", "c"],
        "touché une seconde fois, il sort"
    );
    assert!(
        app.editing_session.is_none(),
        "deux touchers n'écrivent pas"
    );

    let avant = ["a", "b", "c"].map(|id| place(&app, id));
    app.ui.smart_align = false;
    glisser(&mut app, A, (A.0 + 60.0, A.1 - 40.0));
    let apres = ["a", "b", "c"].map(|id| place(&app, id));
    assert_ne!(apres[0], avant[0], "il a bougé");
    let pas = |i: usize| (apres[i].0 - avant[i].0, apres[i].1 - avant[i].1);
    assert_eq!(pas(0), pas(2), "ensemble");
    assert_eq!(apres[1], avant[1], "celui qu'on a retiré reste");
    assert_eq!(choisis(&app), ["a", "c"], "déplacer ne retire personne");

    assert!(app.executer(Commande::Annuler));
    assert_eq!(
        ["a", "b", "c"].map(|id| place(&app, id)),
        avant,
        "un seul pas"
    );
}

#[test]
fn bug_594_le_vide_et_le_bouton_l_eteignent_et_gardent_le_choix() {
    for par_le_bouton in [true, false] {
        let mut app = allume();
        toucher(&mut app, B);
        match par_le_bouton {
            true => toucher_le_bouton(&mut app),
            false => toucher(&mut app, VIDE),
        }
        assert_eq!(app.ui.active_tool, ActiveTool::Select, "{par_le_bouton}");
        assert_eq!(choisis(&app), ["a", "b"], "{par_le_bouton}");
        assert!(!bouton(&app).expect("il se montre encore").1);
        // Éteint, un toucher choisit comme avant.
        toucher(&mut app, C);
        assert_eq!(choisis(&app), ["c"]);
    }
}

/// Glisser dans le vide, ou dans une membrane, choisie ou non, déplace la vue : rien ne s'éteint, rien ne se choisit, rien ne part.
#[test]
fn bug_594_glisser_dans_le_vide_deplace_la_vue() {
    for (depart, choisie) in [(VIDE, false), (DEDANS, false), (DEDANS, true)] {
        let mut app = allume();
        if choisie {
            toucher(&mut app, DEDANS);
        }
        let choix = choisis(&app);
        assert_eq!(choix.contains(&"m".to_string()), choisie);
        let avant = app.store.viewport().x;
        let membrane = place(&app, "m");
        glisser(&mut app, depart, (depart.0 - 90.0, depart.1));
        // La vue suit le doigt d'image en image.
        let periode = std::time::Duration::from_micros(4_167);
        app.horloge.accorder(periode);
        let mut t = std::time::Instant::now();
        for _ in 0..20 {
            t += periode;
            app.horloge.presentee(t, true);
            app.bouger_la_camera(1_440, 900);
        }
        assert!(app.store.viewport().x < avant - 50.0, "{depart:?}");
        assert_eq!(place(&app, "m"), membrane);
        assert_eq!(app.ui.active_tool, ActiveTool::Plusieurs);
        assert_eq!(choisis(&app), choix);
    }
    // Un second doigt n'est pas un toucher non plus.
    let mut app = allume();
    doigt(&mut app, 1, TouchPhase::Started, VIDE);
    doigt(&mut app, 2, TouchPhase::Started, DEDANS);
    doigt(&mut app, 2, TouchPhase::Ended, DEDANS);
    doigt(&mut app, 1, TouchPhase::Ended, VIDE);
    assert_eq!(app.ui.active_tool, ActiveTool::Plusieurs);
}

/// Une membrane est un nœud comme un autre : touchée, elle entre et elle sort. Une photo si petite que ses poignées la couvrent aussi.
#[test]
fn bug_594_une_membrane_et_une_petite_photo_entrent_et_sortent() {
    for (ou, id) in [(DEDANS, "m"), ((1_056.0, 456.0), "i")] {
        let mut app = allume();
        toucher(&mut app, ou);
        assert_eq!(choisis(&app), ["a", id]);
        toucher(&mut app, A);
        assert_eq!(choisis(&app), [id], "seule, ses poignées se montrent");
        toucher(&mut app, ou);
        assert!(choisis(&app).is_empty(), "{id} ne sort pas");
        // Tout retiré, le bouton reste : il dit que le toucher suivant ajoute.
        assert!(bouton(&app).expect("il reste").1);
        toucher(&mut app, B);
        toucher(&mut app, C);
        assert_eq!(choisis(&app), ["b", "c"]);
    }
}

/// L'appui long garde ses deux suites : le menu, et le rectangle, qui ajoute.
#[test]
fn bug_594_l_appui_long_reste() {
    let mut app = allume();
    toucher(&mut app, B);
    tenir(&mut app, B);
    doigt(&mut app, 1, TouchPhase::Ended, B);
    assert!(app.ui.context_menu_at.is_some(), "le menu");
    assert_eq!(choisis(&app), ["a", "b"], "tenir ne retire personne");

    let mut app = allume();
    let (depart, fin) = ((870.0, 300.0), (1_240.0, 160.0));
    tenir(&mut app, depart);
    doigt(&mut app, 1, TouchPhase::Moved, fin);
    doigt(&mut app, 1, TouchPhase::Ended, fin);
    assert_eq!(choisis(&app), ["a", "c"], "le rectangle ajoute");
    assert_eq!(app.ui.active_tool, ActiveTool::Plusieurs);
}

/// Ce qui emporte tout le choix le repose : le toucher suivant choisit comme d'ordinaire.
#[test]
fn bug_594_supprimer_entourer_ecrire_l_eteignent() {
    for commande in [Commande::Supprimer, Commande::Grouper] {
        let mut app = allume();
        toucher(&mut app, B);
        assert!(app.executer(commande));
        assert_eq!(app.ui.active_tool, ActiveTool::Select, "{commande:?}");
    }
    let mut app = allume();
    app.start_text_edit("a".into(), "a".into());
    assert_eq!(app.ui.active_tool, ActiveTool::Select, "écrire");
}

/// À la souris, dans une fenêtre étroite ou par son nom : un clic bascule, un glisser ne retire rien, le rectangle ajoute.
#[test]
fn bug_594_a_la_souris() {
    let geste = |app: &mut GlucoseApp, de: (f64, f64), a: (f64, f64)| {
        app.handle_cursor_moved(PhysicalPosition::new(de.0, de.1));
        app.handle_mouse_down(MouseButton::Left, ECRAN.0, ECRAN.1);
        app.handle_cursor_moved(PhysicalPosition::new(a.0, a.1));
        app.handle_mouse_up(MouseButton::Left);
        image(app);
    };
    let mut app = app();
    assert!(app.executer(Commande::Outil(ActiveTool::Plusieurs)));
    image(&mut app);
    assert!(bouton(&app).expect("armé par son nom, il se voit").1);
    geste(&mut app, A, A);
    geste(&mut app, B, B);
    geste(&mut app, B, (B.0 + 50.0, B.1));
    assert_eq!(choisis(&app), ["a", "b"], "un glisser ne retire personne");
    // Il part de la droite : le coin du groupe, à gauche, a sa poignée.
    geste(&mut app, (1_240.0, 300.0), (880.0, 160.0));
    assert_eq!(choisis(&app), ["a", "b", "c"], "le rectangle ajoute");
    geste(&mut app, A, A);
    assert_eq!(choisis(&app), ["b", "c"]);
    // Dans une membrane, la main tire un rectangle : elle ne l'emporte pas.
    let membrane = place(&app, "m");
    geste(&mut app, DEDANS, (DEDANS.0 + 120.0, DEDANS.1 + 40.0));
    assert_eq!(
        (place(&app, "m"), choisis(&app)),
        (membrane, vec!["b".into(), "c".into()])
    );
    geste(&mut app, VIDE, VIDE);
    assert_eq!(app.ui.active_tool, ActiveTool::Select);
    assert_eq!(choisis(&app), ["b", "c"]);
}

/// Une vidéo touchée se choisit ; elle ne se lance pas.
#[test]
fn bug_594_une_video_se_choisit_sans_se_lancer() {
    let mut app = allume();
    let b = app.store.project.active_board_id.clone();
    let mut film = BoardImage::new("v", 1_200.0, 400.0, 300.0, 200.0);
    (film.is_video, film.src) = (true, Some("une-video.mp4".into()));
    app.store.add_image(&b, film);
    app.store.clear_selection();
    // Rien de choisi, la minicarte serait là.
    app.store.select_annotation("a".into(), false);
    image(&mut app);
    let milieu = (1_200.0, 400.0);
    app.handle_cursor_moved(PhysicalPosition::new(milieu.0, milieu.1));
    assert!(!app.toucher_une_video(), "elle s'est lancée");
    toucher(&mut app, milieu);
    assert!(choisis(&app).contains(&"v".to_string()));
    app.ui.active_tool = ActiveTool::Select;
    assert!(app.toucher_une_video(), "éteint, ▶ la lance");
}
