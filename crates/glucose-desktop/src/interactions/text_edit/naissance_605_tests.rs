//! **Nommer un groupe ne garde pas « Groupe » devant** (🐞 605) : un inconnu a tapé « Personnages » et lu « GroupePersonnages ».

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::interactions::tools::{NEW_MEMBRANE, NEW_STICKY, NEW_TEXT};
use glucose_core::text::Selection;
use glucose_core::types::Annotation;
use winit::dpi::PhysicalPosition;
use winit::event::MouseButton;

fn app(noeud: Annotation) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["welcome-card"]);
    app.store.add_annotation(&b, noeud);
    app.store.set_viewport(
        &b,
        glucose_core::types::Viewport {
            x: 300.0,
            y: 300.0,
            scale: 1.0,
        },
    );
    app.store.select_annotation("n".into(), false);
    app.une_image_sans_fenetre((1_280, 720));
    app
}

fn nomme(texte: &str) -> Annotation {
    let mut m = Annotation::membrane("n", 0.0, 0.0, 400.0, 300.0);
    if let Annotation::Membrane { text, .. } = &mut m {
        *text = Some(texte.into());
    }
    m
}

fn choisi(app: &GlucoseApp) -> Selection {
    app.editing_session.as_ref().expect("on écrit").selection
}

#[test]
fn nom_605_le_nom_de_naissance_se_remplace_par_ou_qu_on_l_ouvre() {
    for (noeud, commande, dit) in [
        (
            nomme(NEW_MEMBRANE),
            Commande::NommerLaMembrane,
            NEW_MEMBRANE,
        ),
        (
            Annotation::text("n", 0.0, 0.0, NEW_TEXT),
            Commande::OuvrirLeChoisi,
            NEW_TEXT,
        ),
        (
            Annotation::sticky("n", 0.0, 0.0, NEW_STICKY),
            Commande::OuvrirLeChoisi,
            NEW_STICKY,
        ),
    ] {
        let mut app = app(noeud);
        assert!(app.executer(commande));
        assert_eq!(choisi(&app), Selection::all(dit), "{dit}, par son bouton");
    }
    // Par un double-clic sur son nom.
    let mut app = app(nomme(NEW_MEMBRANE));
    for _ in 0..2 {
        app.handle_cursor_moved(PhysicalPosition::new(345.0, 290.0));
        app.handle_mouse_down(MouseButton::Left, 1_280.0, 720.0);
        app.handle_mouse_up(MouseButton::Left);
    }
    assert_eq!(choisi(&app), Selection::all(NEW_MEMBRANE), "double-clic");
}

/// Un nom que quelqu'un a écrit garde le curseur où il allait : rien ne s'efface d'une lettre.
#[test]
fn nom_605_un_nom_ecrit_ne_se_choisit_pas_en_entier() {
    let mut app = app(nomme("Groupe de Léa"));
    assert!(app.executer(Commande::NommerLaMembrane));
    assert_ne!(choisi(&app), Selection::all("Groupe de Léa"));
}
