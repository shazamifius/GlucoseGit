//! **Une membrane choisie avec ce qu'elle porte reste entière** (🐞 224) : le rectangle prend la
//! membrane, ses sous-membranes et tous leurs nœuds ; les glisser ne vide aucune d'elles.

use super::tests::{app, drag_by, press_on, release, with_image};
use super::*;
use glucose_core::types::Annotation;
use winit::dpi::PhysicalPosition;
use winit::event::{DeviceId, Touch, TouchPhase};

/// `dehors` ⊃ `dedans` ⊃ la photo `I` et la carte `T` ; `libre` n'est dans rien, `ailleurs` attend
/// à droite. Seuls `choisis` et la photo le sont.
fn choisir(choisis: &[&str]) -> GlucoseApp {
    let mut app = app();
    app.ui.smart_align = false;
    let board = app.store.project.active_board_id.clone();
    let mut poser = |a: Annotation, dans: Option<&str>| {
        let mut a = a;
        a.set_membrane_id(dans.map(str::to_string));
        app.store.add_annotation(&board, a);
    };
    poser(
        Annotation::membrane("ailleurs", 2_000.0, -600.0, 1_600.0, 1_400.0),
        None,
    );
    poser(
        Annotation::membrane("dehors", -300.0, -250.0, 700.0, 500.0),
        None,
    );
    poser(
        Annotation::membrane("dedans", -200.0, -150.0, 450.0, 300.0),
        Some("dehors"),
    );
    poser(Annotation::text("T", -150.0, 80.0, "mot"), Some("dedans"));
    poser(Annotation::text("libre", -290.0, 400.0, "seul"), None);
    with_image(&mut app, "I", 0.0, 0.0);
    app.store.clear_selection();
    for id in choisis {
        app.store.select_annotation(id.to_string(), true);
    }
    app.store.select_image("I".into(), true);
    app
}

/// Un rectangle qui prend `dehors` avec son contenu, et `libre`, hors d'elle.
fn tout_choisi() -> GlucoseApp {
    choisir(&["dehors", "dedans", "T", "libre"])
}

/// La membrane de chacun, dans l'ordre `dehors`, `dedans`, `T`, `I`, `libre`.
fn parents(app: &GlucoseApp) -> [Option<String>; 5] {
    let b = app.store.active_board().expect("un tableau");
    ["dehors", "dedans", "T", "I", "libre"].map(|id| {
        let image = b.images.iter().find(|i| i.id == id);
        match image {
            Some(i) => i.membrane_id.clone(),
            None => (b.annotation(id).expect("un nœud").membrane_id()).map(str::to_string),
        }
    })
}

fn attendus(racine: Option<&str>) -> [Option<String>; 5] {
    [
        racine,
        Some("dehors"),
        Some("dedans"),
        Some("dedans"),
        racine,
    ]
    .map(|p| p.map(str::to_string))
}

/// **Glissée dans le vide, chacun garde sa membrane** — et déplacer ensuite la membrane seule
/// emporte encore tout.
#[test]
fn bug_224_glisser_une_membrane_et_son_contenu_ne_vide_rien() {
    let mut app = tout_choisi();
    assert_eq!(parents(&app), attendus(None), "le témoin");
    press_on(&mut app, "I");
    drag_by(&mut app, 300.0, 6);
    assert_eq!(parents(&app), attendus(None), "sous la main");
    release(&mut app);
    assert_eq!(parents(&app), attendus(None), "lâchés");

    let emport = {
        app.store.clear_selection();
        app.store.select_annotation("dehors".into(), false);
        let tableau = app.store.project.active_board_id.clone();
        app.store.ce_qu_emporte_la_selection(&tableau)
    };
    assert!(["dedans", "T", "I"].iter().all(|id| emport.contient(id)));
    assert!(!emport.contient("libre"));
}

/// **Lâchée dans une autre membrane, elle y entre avec son contenu**, sans que celui-ci change de
/// main ; un `Ctrl+Z` rend tout.
#[test]
fn bug_224_glissee_dans_une_autre_elle_y_entre_entiere() {
    let mut app = tout_choisi();
    press_on(&mut app, "I");
    drag_by(&mut app, 2_700.0, 9);
    release(&mut app);
    assert_eq!(parents(&app), attendus(Some("ailleurs")));
    assert!(app.store.undo());
    assert_eq!(parents(&app), attendus(None), "un seul geste");
}

/// **Une sous-membrane choisie avec ses nœuds sort de sa mère entière** : elle seule change de
/// membrane.
#[test]
fn bug_224_une_sous_membrane_sort_de_sa_mere_avec_ses_noeuds() {
    let mut app = choisir(&["dedans", "T"]);
    press_on(&mut app, "I");
    drag_by(&mut app, 900.0, 6);
    release(&mut app);
    let dedans = || Some("dedans".to_string());
    assert_eq!(parents(&app), [None, None, dedans(), dedans(), None]);
    assert!(app.store.undo());
    assert_eq!(parents(&app), attendus(None), "un seul geste");
}

/// **La même loi au doigt** : le téléphone passe par le même glisser.
#[test]
fn bug_224_au_doigt_rien_ne_se_vide() {
    let mut app = tout_choisi();
    let depart = app.store.viewport().vers_l_ecran((0.0, 0.0));
    let toucher = |app: &mut GlucoseApp, phase, dx: f64| {
        app.toucher(&Touch {
            device_id: DeviceId::dummy(),
            phase,
            location: PhysicalPosition::new(depart.0 + dx, depart.1),
            force: None,
            id: 1,
        });
    };
    let avant = super::tests::image_x(&app, "I");
    toucher(&mut app, TouchPhase::Started, 0.0);
    for pas in 1..=6 {
        toucher(&mut app, TouchPhase::Moved, 50.0 * f64::from(pas));
    }
    toucher(&mut app, TouchPhase::Ended, 300.0);
    assert!(super::tests::image_x(&app, "I") > avant, "elle a glissé");
    assert_eq!(parents(&app), attendus(None));
}

/// **Une membrane n'entre jamais dans ce qu'elle emporte** : `dehors` est choisie sans `dedans`, et
/// la main reste au-dessus de `dedans` pendant tout le geste. L'y ranger ferait une boucle.
#[test]
fn bug_224_une_membrane_n_entre_pas_dans_ce_qu_elle_emporte() {
    let mut app = choisir(&["dehors"]);
    press_on(&mut app, "I");
    drag_by(&mut app, 300.0, 6);
    release(&mut app);
    assert_eq!(parents(&app), attendus(None));
}
