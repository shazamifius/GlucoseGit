//! Fiche 523 : le nom et la touche d'un bouton muet, par la vraie souris et la vraie image.

use crate::app::GlucoseApp;
use crate::ui::nom_du_bouton::ATTENTE;
use crate::ui::ActiveTool;
use std::time::Instant;
use winit::dpi::PhysicalPosition;

fn aller(app: &mut GlucoseApp, (x, y): (f32, f32)) {
    app.handle_cursor_moved(PhysicalPosition::new(f64::from(x), f64::from(y)));
}

/// Les boutons de la barre, telle qu'elle est à l'écran.
fn boutons(app: &GlucoseApp) -> Vec<crate::ui::boutons::TopbarButtonDef> {
    let largeur = app.taille_de_la_fenetre().0;
    crate::ui::bande::la_barre(largeur, &app.ui, &app.renderer.typography, 0).buttons
}

/// La souris reste là : la boucle demande son réveil, puis il vient.
fn attendre(app: &mut GlucoseApp) -> Option<u64> {
    let demande = app.attente_du_nom_du_bouton();
    let fin = Instant::now() + ATTENTE * 3;
    while app.attente_du_nom_du_bouton().is_some() {
        assert!(Instant::now() < fin, "elle ne parle jamais");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    demande
}

#[test]
fn nom_523_chaque_icone_muette_dit_son_nom_quand_la_souris_s_arrete() {
    let mut app = GlucoseApp::new();
    let muets: Vec<_> = (boutons(&app).into_iter())
        .filter(|b| b.label.is_empty())
        .collect();
    assert!(
        muets.len() >= 7,
        "les sept outils au moins : {}",
        muets.len()
    );
    for b in muets {
        aller(&mut app, (b.x + b.w / 2.0, b.y + b.h / 2.0));
        attendre(&mut app);
        assert_eq!(app.ui.nom_du_bouton.dite(), Some(b.nom));
        aller(&mut app, (600.0, 500.0));
        assert_eq!(app.ui.nom_du_bouton.dite(), None, "partie avec la souris");
    }
    assert_eq!(
        app.attente_du_nom_du_bouton(),
        None,
        "rien n'est plus attendu"
    );
}

/// Un bouton qui porte son mot n'a rien à dire de plus.
#[test]
fn nom_523_un_bouton_qui_a_son_mot_se_tait() {
    let mut app = GlucoseApp::new();
    let ecrit = (boutons(&app).into_iter()).find(|b| !b.label.is_empty());
    let b = ecrit.expect("un bouton avec son mot");
    aller(&mut app, (b.x + b.w / 2.0, b.y + b.h / 2.0));
    assert_eq!(app.attente_du_nom_du_bouton(), None);
}

/// Traverser ne dit rien, bouger encore recommence l'attente, et cliquer fait taire.
#[test]
fn nom_523_traverser_ne_dit_rien_et_cliquer_fait_taire() {
    let mut app = GlucoseApp::new();
    let b = (boutons(&app).into_iter())
        .find(|b| b.action == crate::ui::UiAction::SelectTool(ActiveTool::Text))
        .expect("l'outil Texte");
    let centre = (b.x + b.w / 2.0, b.y + b.h / 2.0);
    aller(&mut app, centre);
    assert_eq!(app.ui.nom_du_bouton.dite(), None, "pas en passant");
    std::thread::sleep(ATTENTE / 2);
    aller(&mut app, (centre.0 + 1.0, centre.1));
    let reste = app.attente_du_nom_du_bouton().expect("elle attend");
    let entier = u64::try_from(ATTENTE.as_millis()).expect("court");
    assert!(reste > entier * 3 / 4, "l'attente recommence : {reste} ms");
    attendre(&mut app);
    assert!(app.ui.nom_du_bouton.dite().is_some());
    app.handle_mouse_down(winit::event::MouseButton::Left, 1280.0, 720.0);
    app.handle_mouse_up(winit::event::MouseButton::Left);
    assert_eq!(app.ui.nom_du_bouton.dite(), None);
    assert_eq!(
        app.attente_du_nom_du_bouton(),
        None,
        "elle ne revient pas toute seule"
    );
    assert_eq!(app.ui.active_tool, ActiveTool::Text, "et le clic est passé");
}

/// **Sa touche est celle de son clavier**, et la bulle se pose sous l'icône, dans l'écran.
#[test]
fn nom_523_la_bulle_se_pose_sous_l_icone_avec_sa_touche() {
    use crate::ui::chrome::{parcourir, Morceau};
    let mut app = GlucoseApp::new();
    let b = (boutons(&app).into_iter())
        .find(|b| b.action == crate::ui::UiAction::SelectTool(ActiveTool::Text))
        .expect("l'outil Texte");
    aller(&mut app, (b.x + b.w / 2.0, b.y + b.h / 2.0));
    attendre(&mut app);
    let bulle = |app: &mut GlucoseApp| {
        let ecran = app.taille_de_la_fenetre();
        let (theme, sens, p) = (
            crate::theme::Theme::dark(),
            crate::renderer::sens::SensDesTextes::default(),
            app.pointer(),
        );
        let mut vue = None;
        let kit = (&app.renderer.typography, &theme, &sens);
        parcourir(&app.store, &mut app.ui, kit, (ecran, p), |m| {
            if let Morceau::Tampon {
                nom: "nom-du-bouton",
                origine,
                pixmap,
                ..
            } = m
            {
                vue = Some((
                    origine,
                    pixmap.width(),
                    pixmap.height(),
                    pixmap.data().to_vec(),
                ));
            }
        });
        vue
    };
    let (origine, l, h, avec) = bulle(&mut app).expect("la bulle à l'écran");
    assert!(origine.1 >= b.y + b.h, "sous l'icône");
    let milieu = origine.0 + l as f32 / 2.0;
    assert!((milieu - (b.x + b.w / 2.0)).abs() <= 1.0 || origine.0 == 0.0);
    // Sans raccourci, elle ne dit que le nom : une ligne de moins.
    app.ui.clavier = glucose_core::raccourcis::Clavier::de(Vec::new());
    let (_, l2, h2, sans) = bulle(&mut app).expect("toujours là");
    assert!(h2 < h && (l2, sans) != (l, avec), "{h2} contre {h}");
}

/// **« Ranger » et « Ordonner » disent ce qui les sépare**, même quand leur mot est écrit dans la barre (fiche 587).
#[test]
fn ranger_587_deux_mots_presque_pareils_se_precisent() {
    use crate::ui::UiAction;
    let mut app = GlucoseApp::new();
    for (action, dit) in [
        (UiAction::Ranger, "Ranger les discussions et les membranes"),
        (UiAction::Organize, "Trier les images"),
    ] {
        let b = (boutons(&app).into_iter().find(|b| b.action == action)).expect("dans la barre");
        assert!(!b.label.is_empty(), "son mot est écrit");
        aller(&mut app, (b.x + b.w / 2.0, b.y + b.h / 2.0));
        attendre(&mut app);
        assert_eq!(app.ui.nom_du_bouton.dite(), Some(dit));
    }
}
