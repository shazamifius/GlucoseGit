//! 🐞 373 : un texte raccourci plus tard rend la place qu'écrire lui avait donnée, et ses voisins reviennent.

use super::{app, boite, en_saisie, taper, text_card, GlucoseApp, Rect};
use crate::interactions::text_edit::keys::Command;
use glucose_core::types::Annotation;

/// Rouvre le texte, remplace tout par `texte`, valide.
fn recrire(app: &mut GlucoseApp, texte: &str) {
    let b = app.store.project.active_board_id.clone();
    let la = (app.store.project.annotation(&b, "t")).and_then(|a| a.own_text());
    let la = la.unwrap_or_default().to_string();
    app.start_text_edit("t".into(), la);
    app.apply_text_command(Command::SelectAll, false);
    taper(app, texte);
    app.commit_editing();
}

/// Un texte posé tel quel, dans cette boîte.
fn poser(app: &mut GlucoseApp, id: &str, r: Rect) {
    let b = app.store.project.active_board_id.clone();
    let mut neuf = text_card(id, r.left, r.top, r.width, "une note");
    if let Annotation::Text { height, .. } = &mut neuf {
        *height = Some(r.height);
    }
    app.store.add_annotation(&b, neuf);
}

fn tirer(app: &mut GlucoseApp, id: &str, r: Rect) {
    let b = app.store.project.active_board_id.clone();
    app.store.begin_live_edit();
    app.store.set_annotation_rect(&b, id, r);
    app.store.end_live_edit();
}

/// Le texte écrit sur dix lignes, son voisin poussé ; rend leurs boîtes d'avant.
fn long() -> (GlucoseApp, Rect, Rect) {
    let mut app = en_saisie();
    let avant = (boite(&app, "t"), boite(&app, "dessous"));
    taper(&mut app, &"\nencore une".repeat(9));
    app.commit_editing();
    assert!(boite(&app, "dessous").top > avant.1.top + 50.0);
    (app, avant.0, avant.1)
}

#[test]
fn bug_373_raccourci_dans_une_autre_saisie_tout_revient() {
    let (mut app, t, dessous) = long();
    let grand = (boite(&app, "t"), boite(&app, "dessous"));
    recrire(&mut app, "une ligne");
    assert_eq!(boite(&app, "t"), t);
    assert_eq!(boite(&app, "dessous"), dessous);
    // Un seul geste, et un seul `Ctrl+Z`.
    app.store.undo();
    assert_eq!((boite(&app, "t"), boite(&app, "dessous")), grand);
    app.store.undo();
    assert_eq!((boite(&app, "t"), boite(&app, "dessous")), (t, dessous));
    // Refait, il sait encore d'où il vient.
    app.store.redo();
    recrire(&mut app, "une ligne");
    assert_eq!((boite(&app, "t"), boite(&app, "dessous")), (t, dessous));
}

/// À moitié raccourci, tout est là où écrire moins l'aurait mis ; et dix fois de suite, rien ne dérive.
#[test]
fn bug_373_a_moitie_c_est_avoir_ecrit_moins() {
    let (mut app, t, dessous) = long();
    let mut moins = en_saisie();
    taper(&mut moins, "\nencore une\nencore une");
    moins.commit_editing();
    let voulu = (boite(&moins, "t"), boite(&moins, "dessous"));
    for _ in 0..10 {
        recrire(&mut app, "une ligne\nencore une\nencore une");
        assert_eq!((boite(&app, "t"), boite(&app, "dessous")), voulu);
        recrire(&mut app, &"une ligne\n".repeat(12));
    }
    recrire(&mut app, "une ligne");
    assert_eq!((boite(&app, "t"), boite(&app, "dessous")), (t, dessous));
}

/// Pendant qu'on tape, la boîte garde sa hauteur d'ouverture : elle ne descend qu'une fois validée.
#[test]
fn bug_373_rien_ne_descend_sous_la_frappe() {
    let (mut app, t, _) = long();
    let haut = boite(&app, "t");
    app.start_text_edit("t".into(), "long".into());
    app.apply_text_command(Command::SelectAll, false);
    taper(&mut app, "court");
    assert_eq!(boite(&app, "t"), haut);
    app.commit_editing();
    assert_eq!(boite(&app, "t"), t);
}

/// **Ouvrir puis fermer sans rien écrire ne bouge rien**, même un texte qu'une version d'avant a laissé trop haut.
#[test]
fn bug_373_refermer_sans_ecrire_ne_bouge_rien() {
    let (mut app, t, _) = long();
    let b = app.store.project.active_board_id.clone();
    app.store.begin_live_edit();
    app.store.ecrire_le_texte(&b, "t", "une ligne");
    app.store.end_live_edit();
    let avant = (boite(&app, "t"), boite(&app, "dessous"));
    app.start_text_edit("t".into(), "une ligne".into());
    app.commit_editing();
    assert_eq!((boite(&app, "t"), boite(&app, "dessous")), avant);
    recrire(&mut app, "une autre");
    assert_eq!(boite(&app, "t"), t);
}

/// Une hauteur tirée à la main reste un plancher, même quand on y a écrit davantage depuis.
#[test]
fn bug_373_une_hauteur_tiree_a_la_main_reste() {
    let (mut app, ..) = long();
    let tiree = Rect {
        height: boite(&app, "t").height + 60.0,
        ..boite(&app, "t")
    };
    tirer(&mut app, "t", tiree);
    recrire(&mut app, "une ligne");
    assert_eq!(boite(&app, "t"), tiree);
    recrire(&mut app, &"une ligne\n".repeat(30));
    assert!(boite(&app, "t").height > tiree.height);
    recrire(&mut app, "une ligne");
    assert_eq!(boite(&app, "t"), tiree);
}

/// Un texte arrivé déjà haut, dont aucun geste ne dit pourquoi, garde sa hauteur.
#[test]
fn bug_373_sans_savoir_la_hauteur_reste() {
    let mut app = app();
    let haut = Rect {
        left: 30.0,
        top: 42.0,
        width: 240.0,
        height: 300.0,
    };
    poser(&mut app, "t", haut);
    recrire(&mut app, "deux mots");
    assert_eq!(boite(&app, "t"), haut);
}

/// **Une note posée exprès sur le texte y reste** quand il raccourcit, qu'elle prenne la place d'un voisin poussé ou
/// tienne dans l'écart qui les séparait.
#[test]
fn bug_373_ce_qu_on_a_pose_dessus_ne_bouge_pas() {
    for height in [42.0, 4.0] {
        let (mut app, t, _) = long();
        let posee = Rect {
            left: t.left + 100.0,
            top: t.bottom() + 3.0,
            width: 80.0,
            height,
        };
        poser(&mut app, "note", posee);
        for texte in ["une ligne\ndeux\ntrois", "une ligne"] {
            recrire(&mut app, texte);
            assert_eq!(boite(&app, "note"), posee, "{texte:?}, haute de {height}");
        }
    }
}
