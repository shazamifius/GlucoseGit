//! **La règle du cadre** (🐞 368) : après chaque geste du singe, le cadre d'un groupe est dessiné une fois, sur les nœuds choisis
//! tels qu'ils se voient. Une minimisée visible en laissait une copie à son échelle, à côté.
//!
//! Elle peint une image : elle ne se joue que si un groupe est choisi et qu'une minimisée est là, le seul cas où deux vues du
//! même monde se dessinent.

use crate::app::GlucoseApp;
use crate::renderer::handles::CADRES_DESSINES;
use crate::renderer::reduites::emprise_du_groupe_dessinee;
use glucose_core::membrane_reduite::carte_des_reductions_figee;

const TAILLE: (u32, u32) = (
    crate::app::fenetre::TAILLE_INITIALE.0 as u32,
    crate::app::fenetre::TAILLE_INITIALE.1 as u32,
);

/// Ce que l'œil verrait de faux, s'il y a quelque chose.
pub(super) fn le_cadre_est_a_cote(app: &mut GlucoseApp) -> Option<String> {
    if app.store.k_fige.is_some() && !app.is_dragging_item {
        return Some("la main ne tient plus rien, et les échelles restent figées".into());
    }
    juger(app)?.err()
}

/// Le jugement ; rien si la règle ne peut pas juger : pas de groupe, pas de minimisée, ou une échelle qui s'anime encore.
fn juger(app: &mut GlucoseApp) -> Option<Result<(), String>> {
    let choisis = app.store.selected_annotation_ids.len()
        + app.store.selected_image_ids.len()
        + app.store.selected_folder_ids.len();
    let minimisee = (app.store.active_board()).is_some_and(|b| {
        let mode = |a: &glucose_core::types::Annotation| {
            matches!(a, glucose_core::types::Annotation::Membrane { mode, .. }
                if *mode == glucose_core::types::MembraneMode::Minimized)
        };
        b.annotations.iter().any(mode)
    });
    if choisis < 2 || !minimisee {
        return None;
    }
    CADRES_DESSINES.with(|c| c.borrow_mut().clear());
    app.pixmap = None;
    app.une_image_sans_fenetre(TAILLE);
    // Une échelle qui s'anime change la vue pendant l'image : la règle juge le repos.
    // Elle ne le dit qu'à la boucle, au réveil.
    let ms = app.horloge_ms();
    let anime = (app.renderer).demande_une_image_de_glissade(&app.store, ms);
    if anime || app.une_image_est_demandee() {
        return None;
    }
    let mut dessines = CADRES_DESSINES.with(|c| c.borrow().clone());
    dessines.dedup();
    // Entré dans une minimisée, on la voit à sa taille vraie. Tant que la main tient un nœud, les échelles restent figées, même
    // si une commande a déjà clos le geste dans le journal.
    let (b, figees) = (app.store.active_board()?, app.store.k_fige.as_ref());
    let carte = carte_des_reductions_figee(b, app.focus.membrane(), figees);
    let attendu = emprise_du_groupe_dessinee(&app.store, carte.as_ref()).map(|(r, _)| {
        let vue = app.store.viewport();
        let (x, y) = vue.vers_l_ecran((r.left, r.top));
        let taille = (r.width * vue.scale, r.height * vue.scale);
        [x as f32, y as f32, taille.0 as f32, taille.1 as f32]
    });
    let pres = |a: &[f32; 4], b: &[f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.5);
    let faux: Vec<_> = (dessines.iter())
        .filter(|d| attendu.is_none_or(|a| !pres(d, &a)))
        .collect();
    Some(match faux.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "un cadre en {faux:?}, les nœuds choisis en {attendu:?}"
        )),
    })
}

/// **La scène de sa capture** (26/12) : une minimisée à l'écran, deux notes choisies à côté.
#[test]
fn singe_368_le_cadre_est_sur_les_noeuds() {
    use glucose_core::types::{Annotation, MembraneMode};
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["welcome-card"]);
    app.store.set_viewport(&b, Default::default());
    let mut m = Annotation::membrane("m", 100.0, 300.0, 300.0, 300.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    app.store.add_annotation(&b, m);
    let mut dedans = Annotation::sticky("dedans", 700.0, 900.0, "dedans");
    dedans.set_membrane_id(Some("m".into()));
    app.store.add_annotation(&b, dedans);
    for (id, x) in [("n1", 600.0), ("n2", 900.0)] {
        app.store
            .add_annotation(&b, Annotation::sticky(id, x, 200.0, id));
    }
    app.store.clear_selection();
    app.store.select_annotation("n1".into(), false);
    app.store.select_annotation("n2".into(), true);
    assert_eq!(le_cadre_est_a_cote(&mut app), None);
    let dessines = CADRES_DESSINES.with(|c| c.borrow().len());
    assert!(dessines > 0, "la règle a vu un cadre");
}

/// Le premier vrai jugement, les échelles posées. Une règle qui se tait n'a rien vu.
fn au_repos(app: &mut GlucoseApp, quand: &str) -> Result<(), String> {
    for _ in 0..100 {
        if let Some(dit) = juger(app) {
            return dit;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    panic!("{quand} : la règle n'a jamais jugé");
}

/// **Un nœud tenu, puis lâché** : le contenu d'une minimisée change sous la main. L'échelle attend, et le cadre avec elle, c'est
/// juste, même quand une commande clôt le geste avant la main (graine 91379) ; lâché, elle rejoint la vraie, et la règle juge.
#[test]
fn singe_599_le_cadre_se_juge_aussi_au_lacher() {
    use glucose_core::types::{Annotation, MembraneMode};
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["welcome-card"]);
    app.store.set_viewport(&b, Default::default());
    let mut m = Annotation::membrane("m", 100.0, 300.0, 300.0, 300.0);
    if let Annotation::Membrane { mode, .. } = &mut m {
        *mode = MembraneMode::Minimized;
    }
    app.store.add_annotation(&b, m);
    let note = |id: &str, x: f64| {
        let mut n = Annotation::sticky(id, x, 900.0, id);
        n.set_membrane_id(Some("m".into()));
        n
    };
    app.store.add_annotation(&b, note("n1", 600.0));
    app.store.add_annotation(&b, note("n2", 900.0));
    let choisir = |app: &mut GlucoseApp| {
        app.store.clear_selection();
        app.store.select_annotation("n1".into(), false);
        app.store.select_annotation("n2".into(), true);
    };
    choisir(&mut app);
    assert_eq!(au_repos(&mut app, "avant"), Ok(()), "avant");
    app.init_item_drag(650.0, 950.0);
    app.store.add_annotation(&b, note("loin", 4_000.0));
    choisir(&mut app); // Ajouter un nœud le choisit.
    assert_eq!(au_repos(&mut app, "tenu"), Ok(()), "tenu");
    app.store.end_live_edit();
    assert_eq!(au_repos(&mut app, "clos"), Ok(()), "clos, encore tenu");
    app.finish_item_drag();
    assert!(app.store.k_fige.is_none(), "lâché, rien ne reste figé");
    assert_eq!(au_repos(&mut app, "lâché"), Ok(()), "lâché");
}
