//! **Fermer Glucose ne perd pas les places** (POUSSEES-1) : ce qu'un texte avait écarté avant la fermeture revient quand on
//! l'emporte après.

use super::tests::{application, dossier, noter, rouvrir};
use crate::app::GlucoseApp;
use crate::interactions::text_edit::keys::Command;
use glucose_core::geometry::Rect;
use glucose_core::types::Annotation;
use std::time::{Duration, Instant};

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = &app.store.project.active_board_id;
    (app.store
        .project
        .annotation(b, id)
        .and_then(Annotation::rect))
    .expect("le nœud")
}

fn taper(app: &mut GlucoseApp, id: &str, texte: &str) {
    app.start_text_edit(id.into(), "Une ligne.".into());
    app.apply_text_command(Command::Insert(texte.into()), false);
    app.commit_editing();
}

fn emporter(app: &mut GlucoseApp, id: &str) {
    let b = app.store.project.active_board_id.clone();
    app.store.select_annotation(id.to_string(), false);
    app.store.begin_live_edit();
    app.store.glisser_la_selection(&b, (3000.0, 0.0));
    app.store.end_live_edit();
}

/// Attend la table du passé, comme une image après l'autre.
fn le_passe_est_lu(app: &mut GlucoseApp) {
    let debut = Instant::now();
    while app.disque.poussees_du_passe.is_some() {
        assert!(debut.elapsed() < Duration::from_secs(20), "jamais lu");
        app.recevoir_les_poussees();
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Il écrit deux fois, une avant la fermeture et une après, à côté : le texte emporté, son voisin revient d'où il
/// était au tout début, et se voit encore où il était, prêt à glisser. Ailleurs, rien ne bouge.
#[test]
fn poussees_30_fermer_et_rouvrir_ne_perd_pas_les_places() {
    let d = dossier("poussees-581");
    let chemin = d.join("a.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    noter(&mut app, "t", "Une ligne.");
    noter(&mut app, "voisin", "Le voisin.");
    let b = app.store.project.active_board_id.clone();
    let bas = boite(&app, "t").bottom();
    (app.store).update_annotation(&b, "voisin", |a| a.translate(0.0, bas + 10.0 - a.y()));
    let depart = boite(&app, "voisin");
    taper(&mut app, "t", "\n\nEncore.\n\nEncore.\n\nEt encore.");
    let pousse = boite(&app, "voisin");
    assert!(pousse.top > depart.top + 40.0, "{pousse:?}");
    assert!(app.fermer_le_document());

    let mut app = rouvrir(&d, &chemin);
    assert_eq!(boite(&app, "voisin"), pousse);
    // Un geste du jour, avant que le passé soit lu : les deux tables se rejoignent.
    noter(&mut app, "autre", "Posé après.");
    let loin = |a: &mut Annotation| a.translate(9000.0, 0.0);
    app.store.update_annotation(&b, "autre", loin);
    le_passe_est_lu(&mut app);
    emporter(&mut app, "t");
    assert_eq!(boite(&app, "voisin"), depart);
    app.faire_glisser_les_revenus();
    let ms = app.horloge_ms();
    let (_, dy) = app.renderer.glissements.decalage("voisin", ms);
    assert!(
        dy > 0.0 && dy <= pousse.top - depart.top,
        "il glisse : {dy}"
    );
    // Un seul `Ctrl+Z` défait le départ et le retour.
    assert!(app.store.undo());
    assert_eq!(boite(&app, "voisin"), pousse);
}

/// Un texte qui a écarté son voisin, sans fichier ; et de combien.
fn ecarte(app: &mut GlucoseApp) -> f64 {
    noter(app, "t", "Une ligne.");
    noter(app, "voisin", "Le voisin.");
    let b = app.store.project.active_board_id.clone();
    let bas = boite(app, "t").bottom();
    (app.store).update_annotation(&b, "voisin", |a| a.translate(0.0, bas + 10.0 - a.y()));
    let depart = boite(app, "voisin").top;
    taper(app, "t", "\n\nEncore.\n\nEncore.\n\nEt encore.");
    app.renderer.glissements.poser_tout();
    boite(app, "voisin").top - depart
}

/// Un geste qui fait déjà glisser ce qu'il déplace ne fait pas glisser deux fois ce qui revient.
#[test]
fn poussees_31_un_retour_ne_glisse_qu_une_fois() {
    let mut app = application(&dossier("poussees-581-glisse"));
    let ecart = ecarte(&mut app);
    let b = app.store.project.active_board_id.clone();
    app.en_glissant(&b, |app| emporter(app, "t"));
    app.faire_glisser_les_revenus();
    let ms = app.horloge_ms();
    let (_, dy) = app.renderer.glissements.decalage("voisin", ms);
    assert!(dy > ecart * 0.3 && dy <= ecart, "{dy} pour {ecart}");
}

/// Le passé d'un document qu'on quitte pendant qu'il se lit ne se pose pas sous le suivant.
#[test]
fn poussees_32_le_passe_ne_change_pas_de_document() {
    let d = dossier("poussees-581-quitte");
    let chemin = d.join("a.glucose");
    let mut app = application(&d);
    app.save_to(chemin.clone());
    ecarte(&mut app);
    assert!(app.fermer_le_document());
    let mut app = rouvrir(&d, &chemin);
    assert!(app.disque.poussees_du_passe.is_some());
    app.quitter_le_document();
    assert!(app.disque.poussees_du_passe.is_none());
}
