//! POUSSER-145 lettre à lettre : le document grandit pendant qu'on tape, un seul `Ctrl+Z` au bout.

use crate::app::GlucoseApp;
use crate::interactions::resize::tests::text_card;
use crate::interactions::text_edit::keys::Command;
use glucose_core::geometry::Rect;
use glucose_core::types::Annotation;

const ECART: f64 = 10.0;

fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    app
}

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    (app.store.active_board())
        .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
        .and_then(Annotation::rect)
        .expect("une boîte")
}

/// Un texte d'une ligne, ajusté, et un voisin `ECART` dessous ; la saisie ouverte sur le texte.
fn en_saisie() -> GlucoseApp {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    app.store
        .add_annotation(&board, text_card("t", 30.0, 42.0, 240.0, "une ligne"));
    app.fit_text_card_height("t");
    let bas = boite(&app, "t").bottom();
    (app.store).add_annotation(
        &board,
        text_card("dessous", 30.0, bas + ECART, 240.0, "voisin"),
    );
    app.start_text_edit("t".into(), "une ligne".into());
    app
}

fn taper(app: &mut GlucoseApp, texte: &str) {
    app.apply_text_command(Command::Insert(texte.into()), false);
}

fn l_ecart_est_garde(app: &GlucoseApp) -> bool {
    (boite(app, "dessous").top - (boite(app, "t").bottom() + ECART)).abs() < 1e-6
}

/// Le texte grandit dans le document **pendant** qu'on tape, son voisin s'écarte, et toute la
/// saisie — ses pas et sa validation — se défait d'un seul `Ctrl+Z`.
#[test]
fn test_pousser_145_le_voisin_s_ecarte_pendant_qu_on_tape() {
    let mut app = en_saisie();
    let (depart, voisin) = (boite(&app, "t"), boite(&app, "dessous"));
    let entrees = app.store.undo_depth();
    for i in 2..=8 {
        taper(&mut app, &format!("\nligne {i}"));
    }
    assert!(app.editing_session.is_some(), "toujours en saisie");
    assert!(
        boite(&app, "t").height > depart.height,
        "le document a grandi"
    );
    assert!(l_ecart_est_garde(&app), "le voisin s'écarte, l'écart gardé");
    app.commit_editing();
    assert!(l_ecart_est_garde(&app));
    assert_eq!(app.store.undo_depth(), entrees + 1, "une saisie = un geste");
    assert!(app.store.undo());
    assert_eq!(boite(&app, "t"), depart);
    assert_eq!(boite(&app, "dessous"), voisin);
}

/// Effacer fait remonter, pendant la saisie ; revenue à son départ, elle ne laisse rien à défaire.
#[test]
fn test_pousser_145_effacer_fait_remonter_pendant_qu_on_tape() {
    let mut app = en_saisie();
    let (depart, voisin) = (boite(&app, "t"), boite(&app, "dessous"));
    let entrees = app.store.undo_depth();
    taper(&mut app, "\ndeux\ntrois\nquatre");
    assert!(
        boite(&app, "dessous").top > voisin.top,
        "le cas n'est pas exercé"
    );
    app.apply_text_command(Command::SelectAll, false);
    taper(&mut app, "une ligne");
    assert_eq!(boite(&app, "t"), depart, "jamais sous son origine");
    assert_eq!(boite(&app, "dessous"), voisin, "revenu à sa place");
    app.commit_editing();
    assert_eq!(app.store.undo_depth(), entrees, "rien à défaire");
}

/// Ce qu'une autre main déplace pendant la saisie lui reste : le pas suivant ne le ramène pas.
#[test]
fn test_pousser_145_ce_qu_une_autre_main_prend_lui_reste() {
    let mut app = en_saisie();
    taper(&mut app, "\ndeux\ntrois");
    let board = app.store.project.active_board_id.clone();
    let loin = Rect {
        top: 2000.0,
        ..boite(&app, "dessous")
    };
    app.store.begin_live_edit();
    app.store.set_annotation_rect(&board, "dessous", loin);
    app.store.end_live_edit();
    taper(&mut app, "\nquatre");
    app.apply_text_command(Command::SelectAll, false);
    taper(&mut app, "une ligne");
    app.commit_editing();
    assert_eq!(boite(&app, "dessous"), loin);
}

/// Une hauteur tirée à la main est un plancher : écrire dedans ne la change pas.
#[test]
fn test_pousser_145_une_hauteur_tiree_a_la_main_reste_un_plancher() {
    let mut app = en_saisie();
    let board = app.store.project.active_board_id.clone();
    app.commit_editing();
    let haute = Rect {
        height: 400.0,
        ..boite(&app, "t")
    };
    app.store.begin_live_edit();
    app.store.set_annotation_rect(&board, "t", haute);
    app.store.end_live_edit();
    app.start_text_edit("t".into(), "une ligne".into());
    taper(&mut app, "\ndeux");
    assert_eq!(boite(&app, "t"), haute);
}

/// Deux saisies de suite font deux gestes : le numéro d'une saisie ne sert qu'une fois.
#[test]
fn test_pousser_145_deux_saisies_font_deux_gestes() {
    let mut app = en_saisie();
    let entrees = app.store.undo_depth();
    taper(&mut app, "\ndeux");
    app.commit_editing();
    app.start_text_edit("t".into(), "une ligne\ndeux".into());
    taper(&mut app, "\ntrois");
    app.commit_editing();
    assert_eq!(app.store.undo_depth(), entrees + 2);
}

/// Pendant la saisie, le document a la hauteur que le dessin montre — le texte coupé comme on
/// l'édite, balises comprises, et non comme on le lira.
#[test]
fn test_pousser_145_le_document_a_la_hauteur_que_le_dessin_montre() {
    let mut app = en_saisie();
    taper(&mut app, &" **gras**".repeat(40));
    let r = &app.renderer;
    let ann = (app.store.project.annotation("main", "t")).expect("le texte");
    let montree = crate::renderer::card::boite_montree(
        (&r.typography, &r.math, &r.mises_en_page),
        ann,
        app.editing_session.as_ref(),
    );
    assert_eq!(Some(boite(&app, "t")), montree);
    let lue = crate::renderer::card::text_card_fit_height(
        &r.typography,
        &r.math,
        &app.editing_session.as_ref().expect("en saisie").buffer,
        240.0,
    );
    assert!(boite(&app, "t").height > lue, "le cas n'est pas exercé");
}

/// **🐞 58 : l'espace tapé après un mot ne fait pas aller à la ligne.** Un texte libre, vide,
/// qu'on remplit : « un mot », puis un espace — sa boîte ne bouge pas d'un pixel.
#[test]
fn test_58_un_espace_apres_un_mot_ne_change_pas_la_boite() {
    let mut app = app();
    crate::persist::disque::tests::noter(&mut app, "t", "");
    app.start_text_edit("t".into(), String::new());
    taper(&mut app, "un mot");
    let avant = boite(&app, "t");
    taper(&mut app, " ");
    assert_eq!(boite(&app, "t"), avant, "l'espace n'a pas fait de ligne");
}

/// **🐞 57 : écrire ne fait pas trembler.** Lettre après lettre, aucun bord du texte — ni d'un voisin
/// qu'il pousse — ne recule : la gauche et le haut restent, la droite et le bas ne font que croître.
#[test]
fn test_57_aucun_bord_ne_recule_en_ecrivant() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    crate::persist::disque::tests::noter(&mut app, "t", "");
    let b = boite(&app, "t");
    (app.store).add_annotation(
        &board,
        text_card("a_droite", b.right() + ECART, b.top, 240.0, "voisin"),
    );
    (app.store).add_annotation(
        &board,
        text_card("dessous", b.left, b.bottom() + ECART, 240.0, "voisin"),
    );
    app.start_text_edit("t".into(), String::new());
    // La première lettre remplace la place d'écrire (la largeur d'un texte vide) : on mesure après.
    taper(&mut app, "u");
    let (mut t, mut d, mut s) = (
        boite(&app, "t"),
        boite(&app, "a_droite"),
        boite(&app, "dessous"),
    );
    for lettre in "ne phrase assez longue pour passer à la ligne, \net une autre".chars() {
        taper(&mut app, &lettre.to_string());
        let (t2, d2, s2) = (
            boite(&app, "t"),
            boite(&app, "a_droite"),
            boite(&app, "dessous"),
        );
        assert!(
            t2.left == t.left && t2.top == t.top,
            "le coin bouge à « {lettre} » : {t:?} → {t2:?}"
        );
        assert!(
            t2.right() >= t.right() && t2.bottom() >= t.bottom(),
            "un bord recule à « {lettre} » : {t:?} → {t2:?}"
        );
        assert!(
            d2.left >= d.left && d2.top >= d.top,
            "le voisin de droite recule à « {lettre} » : {d:?} → {d2:?}"
        );
        assert!(
            s2.left >= s.left && s2.top >= s.top,
            "le voisin du dessous recule à « {lettre} » : {s:?} → {s2:?}"
        );
        (t, d, s) = (t2, d2, s2);
    }
}

/// **🐞 57 — ce que la saisie pousse glisse** : le voisin a sa place vraie tout de suite, et se
/// voit encore plus haut, où il était ; rien ne glisse tant qu'on n'a rien poussé.
#[test]
fn test_pousser_57_le_voisin_pousse_glisse() {
    let mut app = en_saisie();
    assert!(app.renderer.glissements.est_vide(), "rien n'a été poussé");
    let avant = boite(&app, "dessous").top;
    taper(&mut app, "\nune deuxième ligne");
    let apres = boite(&app, "dessous").top;
    assert!(apres > avant, "sa place vraie est déjà la neuve");
    let (dx, dy) = app
        .renderer
        .glissements
        .decalage("dessous", app.horloge_ms());
    assert_eq!(dx, 0.0);
    assert!(
        dy < -1.0 && dy > avant - apres - 1e-6,
        "il se voit encore plus haut : {dy} pour une poussée de {}",
        apres - avant
    );
    assert_eq!(
        app.renderer.glissements.decalage("t", app.horloge_ms()),
        (0.0, 0.0),
        "le texte qu'on écrit ne glisse pas : il grandit"
    );
}

/// **🐞 83 : la boîte ne s'effondre plus aux premières lettres** (fiche 349). Un texte neuf, posé
/// par l'outil (« Nouveau texte » sélectionné), qu'on écrit lettre par lettre : sa boîte ne
/// rétrécit jamais pendant la saisie ; à la validation, elle prend la largeur de son texte.
#[test]
fn bug_83_la_boite_ne_retrecit_pas_pendant_la_saisie() {
    use crate::renderer::card::libre::largeur_libre;
    use crate::renderer::richtext::TextMode;
    let mut app = app();
    app.ui.active_tool = crate::ui::ActiveTool::Text;
    assert!(app.place_with_tool(0.0, 0.0));
    let id = app
        .editing_session
        .as_ref()
        .expect("en saisie")
        .ann_id
        .clone();
    let mut avant = boite(&app, &id);
    let naissance = avant;
    for lettre in "Bon".chars() {
        taper(&mut app, &lettre.to_string());
        let apres = boite(&app, &id);
        assert!(
            apres.width >= avant.width && apres.height >= avant.height,
            "la boîte rétrécit à « {lettre} » : {avant:?} → {apres:?}"
        );
        avant = apres;
    }
    assert_eq!(
        avant.width, naissance.width,
        "« Bon » tient dans sa naissance"
    );
    app.commit_editing();
    let r = &app.renderer;
    let attendue = largeur_libre(
        (&r.typography, &r.math, &r.mises_en_page),
        "Bon",
        TextMode::Rendered,
    );
    let validee = boite(&app, &id);
    assert!(
        attendue < naissance.width,
        "« Bon » est plus court que « Nouveau texte »"
    );
    assert_eq!(
        validee.width, attendue,
        "à la validation, la largeur de son texte"
    );
}
