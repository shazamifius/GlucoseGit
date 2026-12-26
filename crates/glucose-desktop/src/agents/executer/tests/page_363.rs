//! 🐞 363 : une IA qui récrit un texte plus long que sa page ne le déplie pas.

use super::{appeler, board};
use crate::app::GlucoseApp;
use glucose_core::store::pousser::hauteur_de_page;
use glucose_core::types::Annotation;

fn hauteur(app: &GlucoseApp) -> f64 {
    let a = app.store.project.annotation(&board(app), "long");
    a.and_then(Annotation::rect).expect("le texte").height
}

#[test]
fn bug_363_une_ia_recrit_une_page_sans_la_deplier() {
    let mut app = GlucoseApp::new();
    let long = "- une ligne\\n".repeat(300);
    let pose = format!(r#"{{"id":"long","texte":"{long}","x":0,"y":0,"largeur":600}}"#);
    appeler(&mut app, "glucose_poser_texte", &pose);
    let page = hauteur_de_page(600.0);
    assert!(hauteur(&app) > page, "posé par une IA, il se montre entier");
    // Une main le ramène à une page.
    let b = board(&app);
    app.store.update_annotation(&b, "long", |a| {
        if let Annotation::Text { height, .. } = a {
            *height = Some(page);
        }
    });
    let ajout = r#"{"id":"long","texte":"\n- la dernière","ajouter":true}"#;
    appeler(&mut app, "glucose_ecrire", ajout);
    assert_eq!(hauteur(&app), page, "ajouter une ligne");
    let recrit = format!(r#"{{"id":"long","texte":"{long}{long}"}}"#);
    appeler(&mut app, "glucose_poser_texte", &recrit);
    assert_eq!(hauteur(&app), page, "le récrire en entier");
    appeler(
        &mut app,
        "glucose_ecrire",
        r#"{"id":"long","texte":"court"}"#,
    );
    assert!(
        hauteur(&app) < page,
        "devenu court, il prend la hauteur de son texte"
    );
}
