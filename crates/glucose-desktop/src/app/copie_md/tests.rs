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

/// Le calme et la rallonge sont passés : le tour suivant peut écrire.
fn le_calme_vient(app: &mut GlucoseApp) {
    let c = &mut app.lancement.copie_md;
    c.calme_depuis = Some(Instant::now() - c.attente());
    c.vue = app.store.version;
}

/// **🐞 468 — une copie ratée ne se dit pas à jour** : le dossier refusé, elle se retente d'elle-même, chaque fois
/// après une attente double ; le dossier rendu, tout s'écrit sans que le document ait bougé, et elle se tait.
#[test]
fn bug_468_une_copie_ratee_se_retente_jusqu_a_ce_que_tout_y_soit() {
    let d = crate::epreuve::Dossier::nouveau("copie-md-468");
    let dossier = d.join("secours");
    // Un fichier tient la place du dossier : le disque refuse, sur chaque système.
    std::fs::write(&dossier, "pris").expect("la place prise");
    let mut app = app_avec_un_texte();
    app.lancement.copie_md.dossier = Some(dossier.clone());
    for tour in 1..4 {
        le_calme_vient(&mut app);
        app.suivre_la_copie_md();
        app.lancement.copie_md.attendre();
        let c = &app.lancement.copie_md;
        assert_eq!(c.ecrite, None, "ratée, elle ne se dit pas à jour");
        assert_eq!(c.attente(), CALME * 2u32.pow(tour), "l'attente double");
        let dit = c.dernier.clone().unwrap_or_default();
        assert!(
            dit.starts_with("échec") && dit.contains("réessaie"),
            "{dit}"
        );
        app.suivre_la_copie_md();
        assert!(app.lancement.copie_md.en_route.is_none(), "pas aussitôt");
    }
    std::fs::remove_file(&dossier).expect("la place rendue");
    le_calme_vient(&mut app);
    app.suivre_la_copie_md();
    app.lancement.copie_md.attendre();
    let c = &app.lancement.copie_md;
    assert_eq!(c.ecrite, Some(app.store.version), "tout y est");
    assert_eq!(c.attente(), CALME);
    let nom = &app.store.project.boards[0].name;
    assert!(dossier.join(nom).join("Mon idée.md").is_file());
    le_calme_vient(&mut app);
    app.suivre_la_copie_md();
    assert!(app.lancement.copie_md.en_route.is_none(), "elle se tait");
}

/// **🐞 468** : un seul fichier refusé suffit pour qu'elle se retente ; et un geste ramène l'attente au calme seul,
/// avec un réveil qui ne reste pas à l'heure lointaine de l'essai d'avant.
#[test]
fn bug_468_un_fichier_refuse_se_retente_et_un_geste_ramene_le_calme() {
    let d = crate::epreuve::Dossier::nouveau("copie-md-468-un");
    let dossier = d.join("secours");
    let mut app = app_avec_un_texte();
    app.lancement.copie_md.dossier = Some(dossier.clone());
    le_calme_vient(&mut app);
    app.suivre_la_copie_md();
    app.lancement.copie_md.attendre();
    let note = dossier
        .join(&app.store.project.boards[0].name)
        .join("Mon idée.md");
    std::fs::remove_file(&note).expect("écrite");
    std::fs::create_dir(&note).expect("un dossier à sa place");
    app.lancement.copie_md.ecrite = None;
    le_calme_vient(&mut app);
    app.suivre_la_copie_md();
    app.lancement.copie_md.attendre();
    assert_eq!(app.lancement.copie_md.ecrite, None, "il en manque un");
    app.suivre_la_copie_md();
    let loin = app.lancement.copie_md.reveil_a.expect("un réveil armé");
    assert!(loin > Instant::now() + CALME, "à l'attente double");

    let b = app.store.project.active_board_id.clone();
    let autre = Annotation::text("u", 900.0, 0.0, "autre");
    app.store.add_annotation(&b, autre);
    app.suivre_la_copie_md();
    let c = &app.lancement.copie_md;
    assert_eq!(c.attente(), CALME, "le document a bougé");
    let pres = c.reveil_a.expect("un réveil armé");
    assert!(pres <= Instant::now() + CALME, "le réveil se rapproche");
}
