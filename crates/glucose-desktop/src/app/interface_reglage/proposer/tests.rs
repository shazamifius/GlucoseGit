//! L'interface neuve se trouve sans chercher (🐞 589) : elle se propose une fois, sans gêner, et « Réglages » se voit partout.

use crate::app::GlucoseApp;
use crate::epreuve::Dossier;
use crate::interactions::question::tests::{entree_n_y_fait_rien, repondre};
use crate::ui::question::{Question, Reponse, Suite};
use crate::ui::ActiveTool;
use std::path::Path;
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

/// Une ouverture qui n'est pas la première, sa première image faite, son « Bienvenue » passé.
fn rouverte(d: &Path) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    app.retrouver_les_reglages(d.to_path_buf());
    app.lancement.deja_ouvert = true;
    app.renderer.horloge_ms = Some(0.0);
    app.ui.current_toast = None;
    app
}

/// Un tour de boucle : la question est-elle là ?
fn se_propose(app: &mut GlucoseApp) -> bool {
    app.proposer_l_interface_neuve();
    matches!(app.ui.question, Some((_, Suite::InterfaceNeuve)))
}

fn message(app: &GlucoseApp) -> String {
    let dit = app.ui.current_toast.as_ref().expect("un message");
    dit.message.clone()
}

/// **« L'essayer » l'allume tout de suite**, et dit comment en revenir ; ni ce lancement ni les suivants ne redemandent, même éteinte.
#[test]
fn neuve_589_l_essayer_l_allume_et_ne_redemande_plus() {
    let d = Dossier::nouveau("neuve-589-oui");
    let mut app = rouverte(&d);
    assert!(se_propose(&mut app));
    let (question, _) = app.ui.question.as_ref().expect("posée");
    assert_eq!(question.interrupteurs.len(), 1, "son image");
    entree_n_y_fait_rien(&mut app);
    repondre(&mut app, Reponse::Oui);
    assert!(app.ui.neuve.is_some(), "tout de suite");
    assert!(message(&app).contains("L'ancienne interface"));
    app.ui.current_toast = None;
    assert!(!se_propose(&mut app));
    let mut autre = rouverte(&d);
    assert!(autre.ui.neuve.is_some(), "retenue");
    assert!(!se_propose(&mut autre));
    autre.basculer_l_interface();
    assert!(!se_propose(&mut autre), "éteinte : il a choisi");
    assert!(!se_propose(&mut rouverte(&d)));
}

/// **« Garder l'ancienne », ou refermer, ne redemande plus**, et dit où la trouver, avec ce que cet écran montre.
#[test]
fn neuve_589_plus_tard_ne_redemande_plus_et_dit_ou() {
    for (sur_le_cote, porte) in [(true, "« Réglages »"), (false, "GLUCOSE")] {
        let d = Dossier::nouveau(&format!("neuve-589-non-{sur_le_cote}"));
        let mut app = rouverte(&d);
        app.ui.rail.actif = sur_le_cote;
        assert!(se_propose(&mut app));
        repondre(&mut app, Reponse::Annuler);
        assert!(app.ui.neuve.is_none());
        assert!(message(&app).contains(porte), "{}", message(&app));
        app.ui.current_toast = None;
        assert!(!se_propose(&mut app));
        assert!(!se_propose(&mut rouverte(&d)), "ni au lancement suivant");
    }
}

/// **Elle attend qu'on ne fasse rien**, puis se pose.
#[test]
fn neuve_589_elle_attend_son_tour() {
    type Occuper = fn(&mut GlucoseApp);
    let occupe: [(&str, Occuper); 8] = [
        ("une autre question", |app| {
            app.demander(Question::default(), Suite::NouveauDocument);
        }),
        ("une frappe", |app| {
            app.start_text_edit("t".into(), "mot".into())
        }),
        ("un message", |app| app.ui.show_toast("Revenu")),
        ("un outil", |app| app.ui.active_tool = ActiveTool::Text),
        ("le menu de la languette", |app| app.ui.rail.ouvert = true),
        ("un glisser", |app| app.is_dragging_item = true),
        ("la vue qui bouge", |app| app.is_panning = true),
        ("un doigt posé", |app| {
            app.toucher(&winit::event::Touch {
                device_id: winit::event::DeviceId::dummy(),
                phase: winit::event::TouchPhase::Started,
                location: PhysicalPosition::new(300.0, 400.0),
                force: None,
                id: 1,
            });
            // Il déplace déjà la vue : ici, lui seul.
            app.is_panning = false;
        }),
    ];
    for (quoi, occuper) in occupe {
        let d = Dossier::nouveau("neuve-589-attend");
        let mut app = rouverte(&d);
        occuper(&mut app);
        assert!(!se_propose(&mut app), "par-dessus {quoi}");
        let mut libre = rouverte(&d);
        assert!(se_propose(&mut libre), "{quoi} fini, elle se pose");
    }
}

/// **Ni à la première ouverture, ni avant la première image, ni sans dossier où retenir la réponse.**
#[test]
fn neuve_589_jamais_a_la_premiere_ouverture() {
    let d = Dossier::nouveau("neuve-589-premiere");
    let mut app = rouverte(&d);
    app.lancement.deja_ouvert = false;
    assert!(!se_propose(&mut app), "l'accueil d'abord");
    app.lancement.deja_ouvert = true;
    app.renderer.horloge_ms = None;
    assert!(!se_propose(&mut app), "l'échelle n'est pas connue");
    assert!(!se_propose(&mut rouverte(Path::new(""))));
}

fn toucher(app: &mut GlucoseApp, (x, y): (f32, f32), (l, h): (f32, f32)) {
    app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), f64::from(y)));
    app.handle_mouse_down(MouseButton::Left, l, h);
    app.handle_mouse_up(MouseButton::Left);
}

/// **Un bouton visible ouvre « Réglages » sur tout écran** : le mot GLUCOSE avec la barre, la case du rail sans elle.
#[test]
fn reglages_589_un_bouton_visible_les_ouvre_a_toute_taille() {
    let (mut par_le_mot, mut par_le_rail) = (0, 0);
    let larges = (0..20).map(|i| (320.0 + 60.0 * i as f32, 700.0));
    for (l, h) in larges.chain([(640.0, 320.0), (800.0, 360.0)]) {
        for s in [1.0, 2.75] {
            let mut app = GlucoseApp::new();
            let ecran = (l * s, h * s);
            app.ui.scale_factor = s;
            let typo = crate::typography::Typography::new();
            crate::ui::rail::decider(&mut app.ui, &typo, &app.store, ecran.0);
            let ou = if app.ui.rail.actif {
                par_le_rail += 1;
                let (x, y, w, h) = crate::ui::rail::layout_rail(&app.ui, &typo, ecran).languette;
                toucher(&mut app, (x + w / 2.0, y + h / 2.0), ecran);
                let rail = crate::ui::rail::layout_rail(&app.ui, &typo, ecran);
                let case = rail.boutons.iter().find(|b| b.nom == "Réglages");
                let b = case.unwrap_or_else(|| panic!("rien n'y mène à {l} × {h}"));
                let dedans = b.x + b.w <= ecran.0 && b.y + b.h <= ecran.1;
                assert!(dedans, "hors de l'écran à {l} × {h}");
                (b.x + b.w / 2.0, b.y + b.h / 2.0)
            } else {
                par_le_mot += 1;
                (40.0 * s, 20.0 * s)
            };
            toucher(&mut app, ou, ecran);
            let ouverts = matches!(app.ui.question, Some((_, Suite::Reglages)));
            assert!(ouverts, "fermés à {l} × {h}, échelle {s}");
        }
    }
    assert!(par_le_mot > 0 && par_le_rail > 0, "les deux se sont vus");
}
