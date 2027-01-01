//! Plusieurs nœuds supprimés se disent, et « Annuler » les rend : eux, et rien d'autre.

use crate::app::GlucoseApp;
use crate::commandes::Commande;
use crate::ui::toast::Bouton;
use glucose_core::types::{Annotation, BoardImage};

const ECRAN: (f32, f32) = (360.0, 780.0);

/// Trois textes, une flèche, deux photos ; rien de choisi, rien à lire.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    for (i, id) in ["a", "b", "c"].into_iter().enumerate() {
        let texte = Annotation::text(id, 0.0, 200.0 * i as f64, id);
        app.store.add_annotation(&b, texte);
    }
    let fleche = Annotation::arrow("f", 500.0, 0.0, 600.0, 0.0);
    app.store.add_annotation(&b, fleche);
    for (i, id) in ["i", "j"].into_iter().enumerate() {
        let photo = BoardImage::new(id, 900.0, 300.0 * i as f64, 100.0, 100.0);
        app.store.add_image(&b, photo);
    }
    app.store.add_board("Ailleurs");
    app.store.set_active_board_id(&b);
    app.store.clear_selection();
    app.ui.current_toast = None;
    app
}

fn choisir(app: &mut GlucoseApp, ids: &[&str]) {
    let (photos, notes) = (ids.iter().map(|i| i.to_string())).partition(|i| i == "i" || i == "j");
    app.store.set_selected_image_ids(photos);
    app.store.set_selected_annotation_ids(notes);
}

fn supprimer(app: &mut GlucoseApp, ids: &[&str]) {
    choisir(app, ids);
    assert!(app.executer(Commande::Supprimer));
}

fn message(app: &GlucoseApp) -> Option<(&str, Option<Bouton>)> {
    (app.ui.current_toast.as_ref()).map(|t| (t.message.as_str(), t.bouton))
}

fn la(app: &GlucoseApp) -> Vec<&str> {
    let b = app.store.active_board().expect("un tableau");
    let notes = b.annotations.iter().map(Annotation::id);
    let mut la: Vec<_> = notes
        .chain(b.images.iter().map(|i| i.id.as_str()))
        .collect();
    la.retain(|id| ["a", "b", "c", "f", "i", "j"].contains(id));
    la
}

/// Le doigt sur le bouton du message, là où il se dessine.
fn toucher_annuler(app: &mut GlucoseApp) {
    app.ui.current_toast.as_ref().expect("un message").montrer();
    let pose = app
        .ui
        .pose_du_message(ECRAN, &app.store, &app.renderer.typography);
    let (x, y, w, h) = pose.and_then(|p| p.bouton).expect("un bouton");
    let ici = winit::dpi::PhysicalPosition::new(f64::from(x + w / 2.0), f64::from(y + h / 2.0));
    app.handle_cursor_moved(ici);
    app.handle_mouse_down(winit::event::MouseButton::Left, ECRAN.0, ECRAN.1);
    app.handle_mouse_up(winit::event::MouseButton::Left);
}

#[test]
fn suppression_591_plusieurs_se_disent_un_seul_se_tait() {
    for (ids, dit) in [
        (&["a"][..], None),
        (&["a", "b", "c"], Some("3 textes supprimés")),
        (&["i", "j"], Some("2 photos supprimées")),
        (&["a", "f", "i"], Some("3 blocs supprimés")),
    ] {
        let mut app = app();
        supprimer(&mut app, ids);
        let attendu = dit.map(|d| (d, Some(Bouton::Annuler)));
        assert_eq!(message(&app), attendu, "{ids:?}");
    }
}

#[test]
fn suppression_591_annuler_les_rend_d_un_appui() {
    let mut app = app();
    let avant: Vec<String> = la(&app).into_iter().map(String::from).collect();
    supprimer(&mut app, &["a", "b"]);
    assert_eq!(la(&app), ["c", "f", "i", "j"]);
    toucher_annuler(&mut app);
    assert_eq!(la(&app), avant);
    assert!(message(&app).is_none_or(|m| m.1.is_none()), "il est parti");
}

/// **Il ne défait jamais autre chose** : ce qui s'est fait depuis, ou déjà défait, l'éteint.
#[test]
fn suppression_591_annuler_ne_defait_qu_elle() {
    type Geste = fn(&mut GlucoseApp);
    let depuis: [(&str, Geste); 3] = [
        ("annulée au clavier", |app| app.annuler_un_geste()),
        ("un texte de plus", |app| {
            let b = app.store.project.active_board_id.clone();
            app.store
                .add_annotation(&b, Annotation::text("z", 0.0, 900.0, "z"));
        }),
        // Il était déjà là : y aller n'écrit rien, et le rang reste le même.
        ("un autre tableau", |app| {
            let autre = app.store.onglets().find(|o| !o.2);
            let autre = autre.map(|o| o.0.to_string()).expect("le second");
            app.store.set_active_board_id(&autre);
        }),
    ];
    for (quoi, geste) in depuis {
        let mut app = app();
        supprimer(&mut app, &["a", "b"]);
        app.tenir_la_suppression();
        assert!(message(&app).is_some(), "rien ne s'est fait : il reste");
        geste(&mut app);
        let pas = app.store.rang_d_annulation();
        // Un appui parti avant l'image suivante ne défait rien.
        let racontee = app.ui.suppression.clone();
        app.annuler_la_suppression();
        assert_eq!(app.store.rang_d_annulation(), pas, "{quoi}");
        app.ui.suppression = racontee;
        app.tenir_la_suppression();
        assert_eq!(app.ui.suppression, None, "{quoi}");
        assert!(
            message(&app).is_none_or(|m| m.1 != Some(Bouton::Annuler)),
            "{quoi} : le bouton mentirait"
        );
    }
}

/// **La pastille dit ce qui vient d'être fait, pas ce qu'elle ferait** (fiche 741) : « Annuler » seul, au-dessus de la rangée, se
/// lisait comme un bouton.
#[test]
fn annuler_741_se_dit_au_passe() {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store.begin_live_edit();
    app.store
        .add_annotation(&b, Annotation::text("t", 0.0, 0.0, "un texte"));
    app.store.end_live_edit();
    app.annuler_un_geste();
    assert_eq!(app.ui.toast_message(), Some("Geste annulé"));
    app.retablir();
    assert_eq!(app.ui.toast_message(), Some("Geste rétabli"));
}
