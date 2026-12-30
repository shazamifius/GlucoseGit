use super::super::*;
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

/// **Un retour parti du bord n'agit pas sur le canevas**, à gauche comme à droite, aussi loin que soit le
/// doigt quand Android l'annule ; le doigt suivant, si.
#[test]
fn retour_249_un_glisser_du_bord_que_le_systeme_prend_ne_pose_rien() {
    let mut app = app((BANDE, BANDE));
    let droite = f64::from(app.taille_de_la_fenetre().0) - 3.0;
    // Très vif, le geste se lève avant d'être annulé.
    let fins = [TouchPhase::Cancelled, TouchPhase::Ended];
    for (x, fin) in [3.0, droite].into_iter().flat_map(|x| fins.map(|f| (x, f))) {
        doigt(&mut app, 1, TouchPhase::Started, (x, 500.0));
        for pas in [30.0, 300.0, 90.0] {
            doigt(&mut app, 1, TouchPhase::Moved, ((x - pas).abs(), 520.0));
        }
        doigt(&mut app, 1, fin, (300.0, 520.0));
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

/// **Un toucher au bord agit, au lever ; un glisser qui descend aussi, d'où il est parti ; un second
/// doigt aussi .** Sans bande (le retour est un bouton), rien n'attend.
#[test]
fn retour_249_un_doigt_au_bord_reste_un_doigt() {
    type Suite = &'static [(u64, TouchPhase, (f64, f64))];
    use TouchPhase::{Ended, Moved, Started};
    let suites: [(f32, Suite); 4] = [
        (BANDE, &[(1, Ended, (3.0, 500.0))]),
        (BANDE, &[(1, Moved, (12.0, 640.0))]),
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
        let r = b.annotations[1].rect().expect("sa boîte");
        let (x, y) = b.viewport.vers_le_monde((3.0, 500.0));
        assert!(
            (r.left - x).abs() < 40.0 && (r.top - y).abs() < 40.0,
            "{r:?} : d'où il est parti"
        );
    }
}

/// **Un doigt de côté qu'Android n'annule pas est à Glucose** : il s'était attardé au bord. Un
/// tremblement, lui, ne décide de rien, et une image lente non plus.
#[test]
fn retour_249_un_doigt_que_le_systeme_n_annule_pas_est_a_glucose() {
    let mut app = app((BANDE, BANDE));
    doigt(&mut app, 1, TouchPhase::Started, (3.0, 500.0));
    doigt(&mut app, 1, TouchPhase::Moved, (4.0, 501.0));
    assert_eq!(posees(&app), 0, "il tremble");
    doigt(&mut app, 1, TouchPhase::Moved, (60.0, 500.0));
    assert_eq!(posees(&app), 0, "l'annulation peut encore venir");
    let a = app.toucher.attente_du_doigt.as_mut().expect("retenu");
    let Etat::DeCote(depuis) = a.etat else {
        panic!("il part de côté : {a:?}");
    };
    a.etat = Etat::DeCote(depuis - ANNULATION * 2);
    doigt(&mut app, 1, TouchPhase::Moved, (70.0, 500.0));
    assert_eq!(posees(&app), 1);
}

/// **Un doigt posé ailleurs pendant un geste retour est un doigt seul** : le premier n'agit jamais.
#[test]
fn retour_249_le_doigt_d_apres_n_attend_pas_l_annulation() {
    let mut app = app((BANDE, BANDE));
    doigt(&mut app, 1, TouchPhase::Started, (3.0, 500.0));
    doigt(&mut app, 1, TouchPhase::Moved, (90.0, 500.0));
    doigt(&mut app, 2, TouchPhase::Started, (600.0, 500.0));
    assert_eq!((posees(&app), app.toucher.doigts.nombre()), (1, 1));
    doigt(&mut app, 1, TouchPhase::Cancelled, (90.0, 500.0));
    assert_eq!((posees(&app), app.toucher.doigts.nombre()), (1, 1));
}
