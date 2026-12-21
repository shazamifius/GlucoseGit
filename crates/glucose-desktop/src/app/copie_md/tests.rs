//! La copie de secours : éteinte par défaut, allumée seulement par son choix, écrite quand le
//! document se tait.

use super::*;
use glucose_core::types::Annotation;

fn app_avec_un_texte() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&b, Annotation::text("t", 0.0, 0.0, "# Mon idée\nle texte"));
    app
}

#[test]
fn la_copie_est_eteinte_par_defaut_et_ne_s_ecrit_pas() {
    let mut app = app_avec_un_texte();
    assert!(app.lancement.copie_md.dossier.is_none());
    app.suivre_la_copie_md();
    assert!(app.lancement.copie_md.en_route.is_none());
    app.montrer_la_copie_md(None);
    let Some((q, Suite::CopieMd)) = &app.ui.question else {
        panic!("la fenêtre de la copie");
    };
    assert!(q.texte.starts_with("Éteinte."), "{}", q.texte);
    let boutons: Vec<&str> = q.choix.iter().map(|(l, _)| l.as_str()).collect();
    assert_eq!(boutons, ["Choisir le dossier…", "Fermer"]);
}

#[test]
fn allumee_la_copie_s_ecrit_quand_le_document_se_tait_et_se_remet_a_jour() {
    let d = crate::epreuve::Dossier::nouveau("copie-md-app");
    let dossier = d.join("secours");
    let mut app = app_avec_un_texte();
    app.lancement.copie_md = CopieMd {
        dossier: Some(dossier.clone()),
        calme_depuis: Some(Instant::now() - CALME),
        ..CopieMd::default()
    };
    // Le document vient de bouger : pas encore calme, rien ne part.
    app.lancement.copie_md.vue = 0;
    app.lancement.copie_md.calme_depuis = Some(Instant::now());
    app.suivre_la_copie_md();
    assert!(app.lancement.copie_md.en_route.is_none(), "écrite trop tôt");
    // Le calme est venu.
    app.lancement.copie_md.calme_depuis = Some(Instant::now() - CALME);
    app.lancement.copie_md.vue = app.store.version;
    app.suivre_la_copie_md();
    assert!(
        app.lancement.copie_md.en_route.is_some(),
        "le calme venu, elle part"
    );
    app.lancement.copie_md.attendre();
    let lu = std::fs::read_to_string(dossier.join("Canvas Principal").join("Mon idée.md")).or_else(
        |_| {
            let b = &app.store.project.boards[0].name;
            std::fs::read_to_string(dossier.join(b).join("Mon idée.md"))
        },
    );
    assert_eq!(lu.expect("le fichier est écrit"), "# Mon idée\nle texte\n");
    assert!(app
        .lancement
        .copie_md
        .dernier
        .as_deref()
        .is_some_and(|d| d.contains("écrit")));
}

/// **🐞 204** : la carte (JSON Canvas) dit la hauteur que le texte montre, pas celle du document.
#[test]
fn bug_204_la_carte_dit_la_hauteur_montree() {
    use crate::persist::export::montree_204_tests::{demandee, sans_la_photo};
    let d = crate::epreuve::Dossier::nouveau("copie-md-204");
    let dossier = d.join("secours");
    let mut app = sans_la_photo();
    app.lancement.copie_md = CopieMd {
        dossier: Some(dossier.clone()),
        calme_depuis: Some(Instant::now() - CALME),
        vue: app.store.version,
        ..CopieMd::default()
    };
    app.suivre_la_copie_md();
    app.lancement.copie_md.attendre();
    let nom = &app.store.project.boards[0].name;
    let carte = std::fs::read_to_string(dossier.join(nom).join(format!("{nom}.canvas")));
    let attendue = format!("\"height\":{}", demandee(&app).round() as i64);
    let carte = carte.expect("la carte");
    assert!(carte.contains(&attendue), "{attendue} dans {carte}");
}
