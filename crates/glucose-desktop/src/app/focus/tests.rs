//! **Le mode Focus, par la vraie application** : on y entre par un geste choisi (FOCUS-1, fiche
//! 95) — plus en zoomant —, le rendu et le clic ne voient plus que la membrane, et `Échap` ou
//! dézoomer en sort.

use crate::app::GlucoseApp;
use glucose_core::types::{Annotation, BoardImage, Viewport};

const ECRAN: (u32, u32) = (1440, 900);

/// Une membrane `M` qui porte `dedans`, une image `dehors` loin d'elle, et une seconde
/// membrane `voisine` à côté.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    if let Some(board) = app.store.active_board_mut() {
        board.annotations.clear();
        board.images.clear();
    }
    app.store
        .add_annotation(&b, Annotation::membrane("M", 0.0, 0.0, 1000.0, 600.0));
    app.store
        .add_image(&b, BoardImage::new("dedans", 500.0, 300.0, 100.0, 80.0));
    app.store
        .add_image(&b, BoardImage::new("dehors", 5000.0, 300.0, 100.0, 80.0));
    app.store.add_annotation(
        &b,
        Annotation::membrane("voisine", 1100.0, 0.0, 300.0, 300.0),
    );
    app.renderer.sync_spatial_index(&app.store);
    app
}

/// La vue centrée sur `M`, à l'échelle `e` : à 3, `M` remplit tout le canevas.
fn regarder_m(app: &mut GlucoseApp, e: f64) {
    let b = app.store.project.active_board_id.clone();
    let bandeau = f64::from(app.ui.header_height());
    let centre_y = bandeau + (f64::from(ECRAN.1) - bandeau) / 2.0;
    app.store.set_viewport(
        &b,
        Viewport {
            x: f64::from(ECRAN.0) / 2.0 - 500.0 * e,
            y: centre_y - 300.0 * e,
            scale: e,
        },
    );
}

/// Le geste choisi : `M` désignée, « Entrer dans la membrane ».
fn entrer_dans_m(app: &mut GlucoseApp) {
    app.store.clear_selection();
    app.store.select_annotation("M".into(), false);
    app.executer(crate::commandes::Commande::EntrerDansLaMembrane);
}

/// **🐞 229 — où l'on est entré se dit une fois, à tous** : le document regardé (la minicarte le lit) et
/// le rendu l'apprennent ensemble, à l'entrée comme à la sortie.
#[test]
fn bug_229_le_document_regarde_sait_ou_l_on_est_entre() {
    let mut app = app();
    regarder_m(&mut app, 1.0);
    let dits = |app: &GlucoseApp| {
        let rendu = app.renderer.focus.membrane().map(str::to_string);
        (app.store.focus.clone(), rendu)
    };
    assert_eq!(dits(&app), (None, None));
    entrer_dans_m(&mut app);
    assert_eq!(dits(&app), (Some("M".into()), Some("M".into())));
    assert!(app.sortir_de_la_membrane());
    assert_eq!(dits(&app), (None, None));
}

/// **FOCUS-1 — remplir l'écran d'une membrane n'y fait plus entrer** ; le geste choisi y entre, et
/// ne montre qu'elle.
#[test]
fn test_focus_1_le_geste_choisi_entre_et_ne_montre_qu_elle() {
    let mut app = app();
    let fond = app.renderer.theme.bg_canvas;
    regarder_m(&mut app, 3.0);
    app.suivre_le_focus(ECRAN);
    assert_eq!(app.focus.membrane(), None, "zoomer ne fait plus entrer");
    assert!(app.renderer.focus.laisse_voir("dehors"));

    entrer_dans_m(&mut app);
    assert_eq!(app.focus.membrane(), Some("M"));
    assert!(app.vol.en_cours(), "la caméra se cale sur la membrane");
    let f = &app.renderer.focus;
    assert!(f.laisse_voir("M") && f.laisse_voir("dedans"));
    assert!(!f.laisse_voir("dehors") && !f.laisse_voir("voisine"));
    assert_ne!(
        app.renderer.theme.bg_canvas, fond,
        "le fond prend sa teinte"
    );

    // Ce qu'on ne voit pas ne s'attrape pas.
    assert!(app.pick_candidates_at(5000.0, 300.0).is_empty());
    assert!(!app.pick_candidates_at(500.0, 300.0).is_empty());
}

/// **FOCUS-1 — `Échap` sort du focus**, et tout se revoit.
#[test]
fn test_focus_1_echap_sort_du_focus() {
    let mut app = app();
    let fond = app.renderer.theme.bg_canvas;
    entrer_dans_m(&mut app);
    assert_eq!(app.focus.membrane(), Some("M"));
    app.escape_gesture();
    assert_eq!(app.focus.membrane(), None);
    assert!(app.renderer.focus.laisse_voir("dehors"));
    assert_eq!(app.renderer.theme.bg_canvas, fond, "le fond revient");
}

/// **FOCUS-1 — « Sortir de la membrane », à la palette**, sort du focus comme `Échap` ; hors du
/// focus, la commande ne fait rien.
#[test]
fn test_focus_1_la_palette_sort_du_focus() {
    let mut app = app();
    let fond = app.renderer.theme.bg_canvas;
    entrer_dans_m(&mut app);
    assert_eq!(app.focus.membrane(), Some("M"));
    app.executer(crate::commandes::Commande::SortirDeLaMembrane);
    assert_eq!(app.focus.membrane(), None);
    assert!(app.renderer.focus.laisse_voir("dehors"));
    assert_eq!(app.renderer.theme.bg_canvas, fond, "le fond revient");
    app.executer(crate::commandes::Commande::SortirDeLaMembrane);
    assert_eq!(app.focus.membrane(), None);
}

#[test]
fn test_dezoomer_sort_du_focus_et_rend_tout() {
    let mut app = app();
    let fond = app.renderer.theme.bg_canvas;
    entrer_dans_m(&mut app);
    regarder_m(&mut app, 3.0);
    app.suivre_le_focus(ECRAN);
    assert_eq!(app.focus.membrane(), Some("M"));

    // Le temps mort du noyau est passé : on peut sortir.
    app.focus.etat.t -= 10_000;
    regarder_m(&mut app, 0.5);
    app.suivre_le_focus(ECRAN);
    assert_eq!(app.focus.membrane(), None);
    assert!(app.renderer.focus.laisse_voir("dehors"));
    assert_eq!(app.renderer.theme.bg_canvas, fond, "le fond revient");
    assert!(!app.pick_candidates_at(5000.0, 300.0).is_empty());
}

/// Le rectangle de sélection, en focus, ne ramasse que ce qui se voit.
#[test]
fn test_le_rectangle_ne_ramasse_que_ce_qui_se_voit() {
    let mut app = app();
    entrer_dans_m(&mut app);
    regarder_m(&mut app, 3.0);
    app.suivre_le_focus(ECRAN);
    app.store.clear_selection();
    let vp = app.store.viewport();
    let (x1, y1) = vp.vers_l_ecran((-100.0, -100.0));
    let (x2, y2) = vp.vers_l_ecran((6000.0, 700.0));
    app.selection_box = Some((x1, y1, x2, y2));
    app.finish_selection_box();
    assert!(app.store.selected_image_ids.contains(&"dedans".to_string()));
    assert!(!app.store.selected_image_ids.contains(&"dehors".to_string()));
    assert!(!app
        .store
        .selected_annotation_ids
        .contains(&"voisine".to_string()));
}

/// Le couleur d'un pixel de l'image rendue par la voie processeur, là où le monde vaut
/// `(wx, wy)`.
fn pixel_du_rendu(app: &mut GlucoseApp, (wx, wy): (f64, f64)) -> [u8; 4] {
    let mut p = tiny_skia::Pixmap::new(ECRAN.0, ECRAN.1).expect("un tampon");
    let guides = glucose_core::smart_align::SnapGuides::default();
    app.renderer.render(
        &mut p.as_mut(),
        &app.store,
        &mut app.ui,
        crate::params::SceneOverlay::sans_rien(&guides),
        crate::params::Pointer { x: -1.0, y: -1.0 },
        crate::renderer::Regard::immobile(),
    );
    let (sx, sy) = app.store.viewport().vers_l_ecran((wx, wy));
    let i = (sy as u32 * ECRAN.0 + sx as u32) as usize * 4;
    let d = p.data();
    [d[i], d[i + 1], d[i + 2], d[i + 3]]
}

/// **🐞 87 — ce que le focus met dehors se dessine encore, et ne s'attrape pas** (demandé :
/// « retrouver les membranes visibles ») : une image posée juste hors de la membrane se voit
/// hors focus comme en focus ; mais la main ne la prend pas.
#[test]
fn test_ce_que_le_focus_met_dehors_se_dessine_et_ne_s_attrape_pas() {
    let mut app = app();
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_image(&b, BoardImage::new("au-bord", 1040.0, 300.0, 40.0, 40.0));
    app.renderer.sync_spatial_index(&app.store);
    regarder_m(&mut app, 1.2);
    let fond = app.renderer.theme.bg_canvas.to_color_u8();
    let hors_focus = pixel_du_rendu(&mut app, (1040.0, 300.0));
    assert_ne!(
        &hors_focus[..3],
        &[fond.red(), fond.green(), fond.blue()][..],
        "hors focus, l'image se voit"
    );

    entrer_dans_m(&mut app);
    app.store.clear_selection();
    assert_eq!(app.focus.membrane(), Some("M"));
    regarder_m(&mut app, 1.2);
    let teinte = app.renderer.theme.bg_canvas.to_color_u8();
    let en_focus = pixel_du_rendu(&mut app, (1040.0, 300.0));
    assert_ne!(
        &en_focus[..3],
        &[teinte.red(), teinte.green(), teinte.blue()][..],
        "en focus, l'image du dehors se voit encore"
    );
    let zone = (1030.0, 290.0, 1090.0, 350.0);
    let rangs = app.renderer.rangs_du_present(&app.store, zone);
    assert!(rangs.is_empty(), "mais la main ne la prend pas : {rangs:?}");
}

/// La sortie se décide **à chaque image où la vue a bougé**, sans qu'aucun geste n'ait à la
/// demander : c'est l'étape du mouvement de l'image qui la porte. L'entrée, jamais (FOCUS-1).
#[test]
fn test_l_image_decide_du_focus_d_elle_meme() {
    let mut app = app();
    regarder_m(&mut app, 3.0);
    app.appliquer_l_elan(ECRAN.0, ECRAN.1);
    assert_eq!(app.focus.membrane(), None, "l'image ne fait pas entrer");
    entrer_dans_m(&mut app);
    app.focus.etat.t -= 10_000;
    regarder_m(&mut app, 0.5);
    app.appliquer_l_elan(ECRAN.0, ECRAN.1);
    assert_eq!(app.focus.membrane(), None, "l'image fait sortir");
}

/// Où ces nœuds se voient à l'écran, sous le focus du moment.
fn a_l_ecran(app: &GlucoseApp) -> Vec<(String, [f64; 3])> {
    let b = app.store.active_board().expect("le tableau");
    let carte = glucose_core::membrane_reduite::carte_des_reductions(b, app.store.focus.as_deref());
    let v = b.viewport;
    ["a", "b"]
        .map(|id| {
            let r = b.annotation(id).expect(id).bounds();
            let r = (carte.as_ref().and_then(|c| c.de(id))).map_or(r, |k| k.boite_vers_le_monde(r));
            let place = [r.left * v.scale + v.x, r.top * v.scale + v.y, r.width];
            (id.to_string(), place.map(|n| (n * 1e3).round() / 1e3))
        })
        .to_vec()
}

/// `m` minimisée, seule ou dans `dehors`, minimisée elle aussi ; deux notes loin de son coin. On y est entré, la vue posée.
fn entre_dans_une_minimisee(portee: bool) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let dans = |mut a: Annotation, m: Option<&str>| {
        a.set_membrane_id(m.map(str::to_string));
        a
    };
    let minimisee = |id: &str, x: f64, l: f64, h: f64| {
        let mut m = Annotation::membrane(id, x, x, l, h);
        if let Annotation::Membrane { mode, .. } = &mut m {
            *mode = glucose_core::types::MembraneMode::Minimized;
        }
        m
    };
    let mut noeuds = vec![
        dans(
            minimisee("m", 400.0, 500.0, 400.0),
            portee.then_some("dehors"),
        ),
        dans(Annotation::sticky("a", 2000.0, 1800.0, "a"), Some("m")),
        dans(Annotation::sticky("b", 2400.0, 1900.0, "b"), Some("m")),
        Annotation::sticky("voisine", 920.0, 400.0, "voisine"),
    ];
    if portee {
        noeuds.push(minimisee("dehors", 0.0, 300.0, 200.0));
    }
    if let Some(b) = app.store.active_board_mut() {
        b.images.clear();
        b.annotations = noeuds;
        b.viewport = Viewport {
            x: -1_400.0,
            y: -1_300.0,
            scale: 0.9,
        };
    }
    let vue = app.store.active_board().map(|b| b.viewport);
    app.entrer_dans("m");
    app.vol = Default::default();
    app.focus.etat.t -= 10_000;
    assert_eq!(app.store.active_board().map(|b| b.viewport), vue);
    app.suivre_le_focus(ECRAN);
    assert_eq!(app.store.focus.as_deref(), Some("m"), "la vue y reste");
    app
}

/// **🐞 378 — entré dans une minimisée, la supprimer ne fait sauter personne** : chaque nœud reste au même point de l'écran,
/// `Ctrl+Z` et `Ctrl+Y` compris. Portée par une autre, on se retrouve dans celle-là.
#[test]
fn bug_378_supprimer_la_minimisee_ou_l_on_est_ne_bouge_personne() {
    for portee in [false, true] {
        let mut app = entre_dans_une_minimisee(portee);
        let la = a_l_ecran(&app);
        let b = app.store.project.active_board_id.clone();
        for tour in 0..2 {
            match tour {
                0 => app.store.remove_annotations(&b, &["m"]),
                _ => assert!(app.store.redo()),
            }
            app.suivre_le_focus(ECRAN);
            assert_eq!(app.store.focus.as_deref(), portee.then_some("dehors"));
            assert_eq!(a_l_ecran(&app), la, "partie, tour {tour}, portée {portee}");
            assert!(app.store.undo());
            app.suivre_le_focus(ECRAN);
            assert_eq!(app.store.focus.as_deref(), Some("m"), "on y est de nouveau");
            assert_eq!(a_l_ecran(&app), la, "rendue, tour {tour}, portée {portee}");
        }
    }
}

/// Sorti pour de bon, ou parti voir ailleurs : la membrane qui revient ne reprend personne.
#[test]
fn bug_378_celle_qui_revient_ne_reprend_que_qui_y_etait() {
    let mut app = entre_dans_une_minimisee(true);
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["m"]);
    app.suivre_le_focus(ECRAN);
    assert!(app.sortir_de_la_membrane());
    assert!(app.store.undo());
    app.suivre_le_focus(ECRAN);
    assert_eq!(app.store.focus, None, "sorti par Échap");

    let mut app = entre_dans_une_minimisee(false);
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["m"]);
    app.suivre_le_focus(ECRAN);
    app.store.set_viewport(
        &b,
        Viewport {
            x: 90_000.0,
            y: 0.0,
            scale: 0.9,
        },
    );
    assert!(app.store.undo());
    app.suivre_le_focus(ECRAN);
    assert_eq!(app.store.focus, None, "la vue est loin");
}

/// **Un autre, resté dehors, supprime la minimisée où je suis** : il en laisse les nœuds là où lui les voyait, et ma caméra les
/// suit. À mon écran, personne ne saute ; quand il la rend, non plus. Un nœud qu'il glisse, lui, n'emmène pas ma vue.
#[test]
fn bug_378_un_autre_supprime_la_minimisee_ou_je_suis() {
    for (portee, passe_par_une_autre) in [(false, false), (true, false), (true, true)] {
        let mut app = entre_dans_une_minimisee(portee);
        let b = app.store.project.active_board_id.clone();
        if passe_par_une_autre {
            let vue = app.store.viewport();
            for m in ["dehors", "m"] {
                app.entrer_dans(m);
                app.vol = Default::default();
                app.focus.etat.t -= 10_000;
                app.store.set_viewport(&b, vue);
                app.suivre_le_focus(ECRAN);
            }
            assert_eq!(app.store.focus.as_deref(), Some("m"));
        }
        let la = a_l_ecran(&app);
        let place = |app: &GlucoseApp| {
            app.store
                .project
                .annotation(&b, "a")
                .map(|a| a.bounds().left)
        };
        let vraie = place(&app);
        // Son geste, tel qu'il l'écrit : il n'est entré nulle part.
        app.store.focus = None;
        app.store.remove_annotations(&b, &["m"]);
        assert_ne!(place(&app), vraie, "chez lui, elle se voyait ailleurs");
        app.suivre_le_focus(ECRAN);
        assert_eq!(app.store.focus.as_deref(), portee.then_some("dehors"));
        assert_eq!(a_l_ecran(&app), la, "partie, portée {portee}");
        assert!(app.store.undo());
        app.suivre_le_focus(ECRAN);
        assert_eq!(app.store.focus.as_deref(), Some("m"), "on y est de nouveau");
        assert_eq!(a_l_ecran(&app), la, "rendue, portée {portee}");

        let vue = app.store.active_board().map(|t| t.viewport);
        app.store
            .update_annotation(&b, "a", |a| a.translate(300.0, 0.0));
        app.suivre_le_focus(ECRAN);
        assert_eq!(app.store.active_board().map(|t| t.viewport), vue, "glissé");
    }
}
