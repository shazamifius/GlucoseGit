//! Un doigt sur une icône sans mot, joué par les événements que `winit` livre.

use crate::app::GlucoseApp;
use crate::ui::boutons::TopbarButtonDef;
use crate::ui::{ActiveTool, UiAction};
use winit::event::TouchPhase::{self, Cancelled, Ended, Moved, Started};

/// La barre, l'outil Texte et son milieu.
fn l_outil_texte() -> (GlucoseApp, TopbarButtonDef, (f64, f64)) {
    let app = GlucoseApp::new();
    let b = bouton(&app, |b| b.action == UiAction::SelectTool(ActiveTool::Text));
    let centre = milieu(&b);
    (app, b, centre)
}

fn bouton(app: &GlucoseApp, lequel: impl Fn(&TopbarButtonDef) -> bool) -> TopbarButtonDef {
    let largeur = app.taille_de_la_fenetre().0;
    let barre = crate::ui::bande::la_barre(largeur, &app.ui, &app.renderer.typography, 0);
    (barre.buttons.into_iter())
        .find(lequel)
        .expect("ce bouton est dans la barre")
}

fn milieu(b: &TopbarButtonDef) -> (f64, f64) {
    (f64::from(b.x + b.w / 2.0), f64::from(b.y + b.h / 2.0))
}

fn jouer(app: &mut GlucoseApp, id: u64, gestes: &[(TouchPhase, (f64, f64))]) {
    for (phase, ici) in gestes {
        app.un_doigt(id, *phase, *ici);
    }
}

/// Quelques images passent : un doigt lâché en mouvement ferait encore glisser le canevas.
fn images(app: &mut GlucoseApp) {
    let mut t = std::time::Instant::now();
    for _ in 0..8 {
        t += std::time::Duration::from_millis(8);
        app.horloge.presentee(t, true);
        app.bouger_la_camera(1280, 720);
    }
}

/// Le doigt tient jusqu'à l'échéance.
fn tenir(app: &mut GlucoseApp) {
    let appui = app.toucher.appui.as_mut().expect("un appui attend");
    appui.echeance = std::time::Instant::now();
    assert_eq!(app.attente_de_l_appui(), Some(0), "elle relit les doigts");
    assert_eq!(app.attente_de_l_appui(), None);
}

/// **Tenue, l'icône dit son nom et ne fait rien** ; le nom reste à lire, et le toucher suivant l'efface.
#[test]
fn nom_600_une_icone_tenue_dit_son_nom_sans_rien_faire() {
    let (mut app, b, ici) = l_outil_texte();
    for _ in 0..2 {
        jouer(&mut app, 1, &[(Started, ici)]);
        assert_eq!(app.ui.nom_du_bouton.dite(), None, "le toucher l'efface");
        tenir(&mut app);
        assert_eq!(app.ui.nom_du_bouton.dite(), Some(b.nom));
        jouer(&mut app, 1, &[(Ended, ici)]);
        assert_eq!(app.ui.nom_du_bouton.dite(), Some(b.nom), "le doigt parti");
        assert_eq!(app.ui.active_tool, ActiveTool::Select, "rien n'est pris");
        assert_eq!(app.ui.context_menu_at, None, "et aucun menu");
    }
    jouer(
        &mut app,
        1,
        &[(Started, (600.0, 500.0)), (Ended, (600.0, 500.0))],
    );
    assert_eq!(app.ui.nom_du_bouton.dite(), None);
}

/// **Touchée, elle fait ce qu'elle dit**, au lever ; un bouton qui porte son mot répond dès l'appui, comme avant.
#[test]
fn nom_600_une_icone_touchee_repond_au_lever() {
    let (mut app, _, ici) = l_outil_texte();
    jouer(&mut app, 1, &[(Started, ici)]);
    assert_eq!(app.ui.active_tool, ActiveTool::Select, "pas encore");
    jouer(&mut app, 1, &[(Moved, (ici.0 + 1.0, ici.1)), (Ended, ici)]);
    assert_eq!(app.ui.active_tool, ActiveTool::Text);
    assert_eq!(app.ui.nom_du_bouton.dite(), None);
    assert!(app.toucher.appui.is_none() && !app.un_doigt_est_pose());

    let aimant = bouton(&app, |b| b.action == UiAction::ToggleMagnet);
    assert!(!aimant.label.is_empty(), "il porte son mot");
    let avant = app.ui.smart_align;
    jouer(&mut app, 1, &[(Started, milieu(&aimant))]);
    assert_ne!(app.ui.smart_align, avant);
    jouer(&mut app, 1, &[(Ended, milieu(&aimant))]);
}

/// **Parti ailleurs, pris par le système, ou rejoint par un autre doigt** : rien ne se passe, et le doigt suivant n'est pas perdu.
#[test]
fn nom_600_un_doigt_qui_part_ne_presse_rien() {
    let (mut app, _, ici) = l_outil_texte();
    let loin = (ici.0 + 200.0, ici.1 + 200.0);
    let partis: [&[(TouchPhase, (f64, f64))]; 3] = [
        &[(Started, ici), (Moved, loin), (Ended, loin)],
        &[(Started, ici), (Moved, loin), (Moved, ici), (Ended, ici)],
        &[(Started, ici), (Cancelled, ici)],
    ];
    let vue = app.store.viewport();
    for gestes in partis {
        jouer(&mut app, 1, gestes);
        assert_eq!(app.ui.active_tool, ActiveTool::Select, "{gestes:?}");
        images(&mut app);
        assert_eq!(app.store.viewport(), vue, "le canevas ne suit pas");
        assert!(app.toucher.appui.is_none(), "rien n'attend plus");
    }
    jouer(&mut app, 1, &[(Started, ici)]);
    jouer(&mut app, 2, &[(Started, loin), (Ended, loin)]);
    jouer(&mut app, 1, &[(Ended, ici)]);
    assert_eq!(app.ui.active_tool, ActiveTool::Select);
    jouer(&mut app, 1, &[(Started, ici), (Ended, ici)]);
    assert_eq!(app.ui.active_tool, ActiveTool::Text, "le suivant compte");
}

/// **Dans la bande du geste retour aussi** : une icône tout au bord dit son nom, et le geste du système ne la presse pas.
#[test]
fn nom_600_au_bord_de_l_ecran_aussi() {
    let (mut app, b, ici) = l_outil_texte();
    app.ui.marges.gestes = (b.x + b.w, 0.0);
    jouer(&mut app, 1, &[(Started, ici)]);
    tenir(&mut app);
    assert_eq!(app.ui.nom_du_bouton.dite(), Some(b.nom));
    let cote = (ici.0 + 60.0, ici.1);
    jouer(&mut app, 1, &[(Ended, ici), (Started, ici), (Moved, cote)]);
    jouer(&mut app, 1, &[(Cancelled, cote)]);
    assert_eq!(app.ui.active_tool, ActiveTool::Select);
}

/// **Une icône au bord, partie de côté : rien** (🐞 422), même quand le système laisse passer le geste et que le doigt s'attarde.
#[test]
fn bug_422_une_icone_au_bord_partie_de_cote_ne_presse_rien() {
    let (mut app, b, ici) = l_outil_texte();
    app.ui.marges.gestes = (b.x + b.w, 0.0);
    let cote = (ici.0 + 60.0, ici.1);
    jouer(&mut app, 1, &[(Started, ici), (Moved, cote)]);
    std::thread::sleep(super::super::ANNULATION + std::time::Duration::from_millis(20));
    jouer(&mut app, 1, &[(Moved, cote), (Ended, cote)]);
    assert_eq!(app.ui.active_tool, ActiveTool::Select);
}
