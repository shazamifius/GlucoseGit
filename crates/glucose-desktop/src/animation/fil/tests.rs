use super::*;
use crate::animation::designation::de;
use crate::app::GlucoseApp;
use crate::ui::ActiveTool;
use glucose_core::types::{Annotation, Viewport};

const TAILLE: (u32, u32) = (1200, 800);

/// Une flèche d'un nœud à l'autre.
fn relier(app: &mut GlucoseApp, id: &str, de: &str, vers: &str) {
    let board = app.store.project.active_board_id.clone();
    let mut fleche = Annotation::arrow(id, 300.0, 320.0, 500.0, 320.0);
    if let Annotation::Arrow {
        source_id,
        target_id,
        ..
    } = &mut fleche
    {
        (*source_id, *target_id) = (Some(de.into()), Some(vers.into()));
    }
    app.store.add_annotation(&board, fleche);
}

/// Une question, sa réponse, et un texte à part ; rien n'est choisi, vu à la taille réelle.
fn conversation() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    for (id, x) in [("question", 100.0), ("reponse", 500.0), ("ailleurs", 900.0)] {
        let mut texte = Annotation::text(id, x, 300.0, "mot");
        if let Annotation::Text { width, height, .. } = &mut texte {
            (*width, *height) = (Some(120.0), Some(60.0));
        }
        app.store.add_annotation(&board, texte);
    }
    relier(&mut app, "f", "question", "reponse");
    app.store.clear_selection();
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    app.store.set_viewport(&board, vue);
    app
}

/// Où en sont la question, la réponse et l'autre, une fois la transition finie.
fn posees(app: &mut GlucoseApp) -> [Option<f32>; 3] {
    app.suivre_la_designation();
    app.click_epoch -= std::time::Duration::from_millis(250);
    let liste = app.suivre_la_designation();
    ["question", "reponse", "ailleurs"].map(|id| de(&liste, id))
}

fn choisir(app: &mut GlucoseApp, ids: &[&str]) {
    let ids = ids.iter().map(|i| i.to_string()).collect();
    app.store.set_selected_annotation_ids(ids);
}

/// **Choisir un texte éclaire son fil**, d'un bout comme de l'autre ; lâcher l'éteint ; ni un texte seul, ni deux ne l'allument.
#[test]
fn fil_681_choisir_un_texte_eclaire_son_fil() {
    let mut app = conversation();
    assert_eq!(posees(&mut app), [None; 3], "rien n'est choisi");
    let allume = [Some(DU_FIL), Some(DU_FIL), None];
    for l_un in ["question", "reponse"] {
        choisir(&mut app, &[l_un]);
        assert_eq!(posees(&mut app), allume, "depuis {l_un}");
    }
    for rien in [&[][..], &["ailleurs"], &["question", "reponse"], &["f"]] {
        choisir(&mut app, rien);
        assert_eq!(posees(&mut app), [None; 3], "{rien:?}");
    }
}

/// **Un fil qui grandit s'allume plus loin**, sans qu'on rechoisisse : une IA vient de répondre.
#[test]
fn fil_681_une_reponse_qui_arrive_entre_dans_le_fil() {
    let mut app = conversation();
    choisir(&mut app, &["question"]);
    assert_eq!(posees(&mut app), [Some(DU_FIL), Some(DU_FIL), None]);
    relier(&mut app, "g", "reponse", "ailleurs");
    choisir(&mut app, &["question"]);
    assert_eq!(posees(&mut app), [Some(DU_FIL); 3]);
}

/// **Une flèche qu'on survole montre encore ses deux bouts** dans un fil allumé ; l'outil Flèche armé, le fil se tait : la lueur
/// dit alors où la flèche va se lier, et rien d'autre.
#[test]
fn fil_681_une_fleche_parle_plus_fort_que_le_fil() {
    let mut app = conversation();
    choisir(&mut app, &["question"]);
    app.ui.fleche_survolee = Some("f".into());
    assert_eq!(posees(&mut app), [Some(1.0), Some(1.0), None]);
    app.ui.fleche_survolee = None;
    assert_eq!(posees(&mut app), [Some(DU_FIL), Some(DU_FIL), None]);
    app.ui.active_tool = ActiveTool::Arrow;
    assert_eq!(posees(&mut app), [None; 3]);
}

/// **On le voit** : juste sous la réponse, la nuit s'éclaire quand on choisit la question, et retombe quand on lâche.
#[test]
fn fil_681_la_lueur_de_la_reponse_se_voit() {
    let mut app = conversation();
    let dessous = |app: &mut GlucoseApp| {
        app.une_image_sans_fenetre(TAILLE);
        app.click_epoch -= std::time::Duration::from_millis(250);
        app.une_image_sans_fenetre(TAILLE);
        let boite = (app.store.active_board())
            .and_then(|b| b.annotations.iter().find(|a| a.id() == "reponse"))
            .and_then(Annotation::rect)
            .expect("sa boîte");
        // Loin de la flèche, là où la lueur du repos s'éteint.
        let (x, y) = (
            boite.left + boite.width / 2.0,
            boite.top + boite.height + 40.0,
        );
        let image = app.pixmap.as_ref().expect("une image");
        let p = image.pixel(x as u32, y as u32).expect("dans l'écran");
        u32::from(p.red()) + u32::from(p.green()) + u32::from(p.blue())
    };
    let repos = dessous(&mut app);
    choisir(&mut app, &["question"]);
    let allumee = dessous(&mut app);
    assert!(allumee > repos + 6, "{repos} puis {allumee}");
    choisir(&mut app, &[]);
    assert_eq!(dessous(&mut app), repos, "elle retombe");
}
