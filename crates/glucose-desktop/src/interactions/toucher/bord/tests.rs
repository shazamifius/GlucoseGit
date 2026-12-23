use super::*;
use crate::ui::ActiveTool;

const BANDE: f32 = 80.0;

/// Le post-it en main, un écran dont le système réserve les bords.
fn app(gestes: (f32, f32)) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.ui.marges.gestes = gestes;
    app.ui.active_tool = ActiveTool::Sticky;
    app
}

fn doigt(app: &mut GlucoseApp, id: u64, phase: TouchPhase, ici: (f64, f64)) {
    app.un_doigt(id, phase, ici);
}

fn posees(app: &GlucoseApp) -> usize {
    app.store.active_board().expect("ici").annotations.len() - 1
}

/// **Un retour parti du bord n'agit pas sur le canevas**, à gauche comme à droite ; le doigt suivant, si.
#[test]
fn retour_249_un_glisser_du_bord_que_le_systeme_prend_ne_pose_rien() {
    let mut app = app((BANDE, BANDE));
    let droite = f64::from(app.taille_de_la_fenetre().0) - 3.0;
    for x in [3.0, droite] {
        doigt(&mut app, 1, TouchPhase::Started, (x, 500.0));
        doigt(&mut app, 1, TouchPhase::Moved, ((x - 30.0).abs(), 500.0));
        doigt(
            &mut app,
            1,
            TouchPhase::Cancelled,
            ((x - 30.0).abs(), 500.0),
        );
        assert_eq!(posees(&app), 0, "parti de {x}");
        assert_eq!(app.ui.active_tool, ActiveTool::Sticky, "l'outil reste");
        assert_eq!(app.toucher.doigts.nombre(), 0);
    }
    doigt(&mut app, 2, TouchPhase::Started, (600.0, 500.0));
    assert_eq!(
        posees(&app),
        1,
        "hors de la bande, l'appui agit tout de suite"
    );
}

/// **Un toucher au bord agit, au lever ; un glisser qui sort de la bande aussi, d'où il est parti ; un
/// second doigt aussi.** Sans bande (le retour est un bouton), rien n'attend.
#[test]
fn retour_249_un_doigt_au_bord_reste_un_doigt() {
    type Suite = &'static [(u64, TouchPhase, (f64, f64))];
    use TouchPhase::{Ended, Moved, Started};
    let suites: [(f32, Suite); 4] = [
        (BANDE, &[(1, Ended, (3.0, 500.0))]),
        (BANDE, &[(1, Moved, (90.0, 500.0))]),
        (BANDE, &[(2, Started, (600.0, 500.0))]),
        (0.0, &[]),
    ];
    for (bande, suite) in suites {
        let mut app = app((bande, bande));
        doigt(&mut app, 1, Started, (3.0, 500.0));
        assert_eq!(posees(&app), usize::from(bande == 0.0), "à l'appui");
        for (id, phase, ici) in suite {
            doigt(&mut app, *id, *phase, *ici);
        }
        assert_eq!(posees(&app), 1, "{suite:?}");
        let b = app.store.active_board().expect("ici");
        let gauche = b.annotations[1].rect().expect("sa boîte").left;
        let attendu = b.viewport.vers_le_monde((3.0, 500.0)).0;
        assert!(
            (gauche - attendu).abs() < 40.0,
            "{gauche} : d'où il est parti"
        );
    }
}
