//! LECTEUR-1 — **aucun geste refusé à qui ne fait que regarder ne se dit fait** : le message à l'écran est le refus.

use crate::app::GlucoseApp;
use glucose_core::types::Annotation;

/// Un canevas d'une note, choisie, que ce code laisse seulement regarder — ou aussi changer.
fn devant_une_note(ecrivain: bool) -> (GlucoseApp, String) {
    let mut app = GlucoseApp::new();
    let t = app.store.project.active_board_id.clone();
    let note = Annotation::text("n", 0.0, 0.0, "une note");
    app.store.add_annotation(&t, note);
    assert!(app.store.rejoindre("c9", ecrivain, 0));
    app.store.set_selected_annotation_ids(vec!["n".into()]);
    app.ui.current_toast = None;
    (app, t)
}

/// La fin d'un tour de boucle : ce qui part, puis ce qui s'en dit ; rend le message à l'écran.
fn dit_a_la_fin_du_tour(app: &mut GlucoseApp) -> String {
    let defaits = app.faire_partir();
    app.dire_les_croisements(Vec::new(), defaits);
    app.ui.toast_message().unwrap_or_default().to_string()
}

#[test]
fn refus_265_aucun_geste_d_un_lecteur_ne_se_dit_fait() {
    type Main = fn(&mut GlucoseApp, &str);
    let gestes: [(&str, Main); 5] = [
        ("supprimer", |app, _| app.delete_selection()),
        ("dupliquer", |app, _| app.duplicate_selection()),
        ("déplacer", |app, _| app.nudge((1.0, 0.0), false)),
        ("coller", |app, t| app.coller_un_texte(t, (0.0, 0.0), "x")),
        ("poser un lien", |app, t| {
            let dit = app.place_link(t, "https://exemple.fr/", (0.0, 0.0));
            app.dire_le_depot(dit);
        }),
    ];
    for (nom, geste) in gestes {
        let (mut app, t) = devant_une_note(false);
        let present = app.store.project.clone();
        geste(&mut app, &t);
        assert_eq!(app.store.project, present, "{nom} : rien ne bouge");
        let dit = dit_a_la_fin_du_tour(&mut app);
        assert!(
            dit.starts_with("Ton code ne fait que regarder"),
            "{nom} : « {dit} »"
        );
    }
}

/// **Couper là où l'on ne fait que regarder** copie, ne retire rien, et dit les deux ; ailleurs, il retire et dit « coupé ».
#[test]
fn refus_265_couper_sans_pouvoir_ecrire_copie_et_le_dit() {
    for (ecrivain, attendu, retires) in [
        (
            false,
            "1 nœud copié. Rien n'est retiré : ton code ne fait que regarder",
            0,
        ),
        (true, "1 nœud coupé", 1),
    ] {
        let (mut app, t) = devant_une_note(ecrivain);
        let combien = |app: &GlucoseApp| app.store.board(&t).unwrap().annotations.len();
        let avant = combien(&app);
        app.copy_selection(true);
        app.copie_prise_pour_l_epreuve();
        assert_eq!(dit_a_la_fin_du_tour(&mut app), attendu);
        assert_eq!(avant - combien(&app), retires, "{attendu}");
    }
}
