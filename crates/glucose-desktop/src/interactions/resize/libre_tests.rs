//! **TEXT-FIT-3 — un texte libre s'élargit en écrivant** (fiche 197), joué sur le vrai
//! `GlucoseApp` : on tape, on tire son bord, on défait.

use super::tests::{app, drag_by, press_handle, release, render, text_card};
use super::Handle;
use crate::app::GlucoseApp;
use crate::interactions::text_edit::keys::Command;
use crate::renderer::card::libre::LARGEUR_LIBRE;
use crate::renderer::card::text_card_fit_height;
use glucose_core::geometry::Rect;
use glucose_core::store::pousser::{hauteur_de_page, LARGEUR_DE_LECTURE};
use glucose_core::types::{Annotation, DEFAULT_TEXT_CARD_WIDTH};

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    (app.store.active_board())
        .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
        .and_then(Annotation::rect)
        .expect("une boîte")
}

fn libre(app: &GlucoseApp, id: &str) -> bool {
    (app.store.active_board())
        .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
        .is_some_and(|a| matches!(a, Annotation::Text { libre: true, .. }))
}

/// Un texte posé comme l'outil Texte le pose, vide, en saisie.
fn texte_neuf() -> GlucoseApp {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let (typo, math) = (&app.renderer.typography, &app.renderer.math);
    let carte = crate::interactions::tools::text_card(typo, math, "t", 0.0, 0.0, "");
    app.store.add_annotation(&board, carte);
    app.start_text_edit("t".into(), String::new());
    app
}

fn taper(app: &mut GlucoseApp, texte: &str) {
    app.apply_text_command(Command::Insert(texte.into()), false);
}

/// Le nombre de lignes d'un texte rendu à cette largeur, par sa hauteur.
fn hauteur_a(app: &GlucoseApp, texte: &str, largeur: f64) -> f64 {
    let (typo, math) = (&app.renderer.typography, &app.renderer.math);
    text_card_fit_height(typo, math, texte, largeur)
}

/// **Il s'élargit avec sa ligne, puis passe à la ligne** : un mot le laisse à sa naissance, une ligne
/// moyenne l'élargit sans la couper, une longue phrase l'arrête à la mesure.
#[test]
fn libre_197_un_texte_neuf_s_elargit_puis_passe_a_la_ligne() {
    let mut app = texte_neuf();
    assert!(libre(&app, "t"), "l'outil Texte le pose libre");
    let naissance = boite(&app, "t").width;
    taper(&mut app, "Bonjour");
    let court = boite(&app, "t").width;
    // 🐞 83 (fiche 349) : pendant la saisie, jamais sous sa largeur de naissance.
    assert_eq!(court, naissance, "un mot le laisse à sa naissance");
    let ligne = " tout le monde, voici une ligne moyenne";
    taper(&mut app, ligne);
    let moyen = boite(&app, "t");
    let texte = format!("Bonjour{ligne}");
    assert!(moyen.width > DEFAULT_TEXT_CARD_WIDTH && moyen.width < f64::from(LARGEUR_LIBRE));
    let une_ligne = hauteur_a(&app, "Bonjour", f64::from(LARGEUR_LIBRE));
    assert_eq!(moyen.height, une_ligne, "sa ligne tient sur une ligne");
    assert_eq!(
        hauteur_a(&app, &texte, moyen.width),
        une_ligne,
        "à sa largeur, la mise en page ne coupe pas"
    );
    let suite = " et encore des mots".repeat(12);
    taper(&mut app, &suite);
    let long = boite(&app, "t");
    assert!(long.width <= f64::from(LARGEUR_LIBRE), "arrêté à la mesure");
    assert!(long.height > une_ligne, "puis il passe à la ligne");
    let texte = format!("{texte}{suite}");
    assert_eq!(
        hauteur_a(&app, &texte, long.width),
        hauteur_a(&app, &texte, f64::from(LARGEUR_LIBRE)),
        "sa plus longue ligne : il coupe comme à la mesure"
    );
}

/// **Tirer son bord le fixe**, dans le même geste : un `Ctrl+Z` rend la largeur et la liberté.
/// Tirer le bas seul ne le fixe pas.
#[test]
fn libre_197_tirer_le_bord_fixe_la_largeur() {
    let mut app = texte_neuf();
    taper(&mut app, "Un texte");
    app.commit_editing();
    render(&mut app);
    let avant = boite(&app, "t");
    press_handle(&mut app, avant, Handle::Bottom);
    drag_by(&mut app, 0.0, 40.0, 2);
    release(&mut app);
    assert!(libre(&app, "t"), "tirer le bas ne fixe pas la largeur");
    let haut = boite(&app, "t");
    press_handle(&mut app, haut, Handle::Right);
    drag_by(&mut app, 120.0, 0.0, 2);
    release(&mut app);
    assert!(!libre(&app, "t"), "tirer le bord la fixe");
    let tiree = boite(&app, "t").width;
    app.start_text_edit("t".into(), "Un texte".into());
    taper(
        &mut app,
        " qui garde maintenant la largeur qu'on lui a donnée",
    );
    assert_eq!(boite(&app, "t").width, tiree, "fixé, il garde sa largeur");
    app.commit_editing();
    app.store.undo();
    app.store.undo();
    assert!(
        libre(&app, "t") && boite(&app, "t").width == haut.width,
        "un Ctrl+Z"
    );
}

/// **Un texte d'avant garde sa largeur** : seul l'outil Texte pose un texte libre.
#[test]
fn libre_197_un_texte_d_avant_garde_sa_largeur() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let carte = super::tests::text_card("t", 0.0, 0.0, 240.0, "Un texte");
    app.store.add_annotation(&board, carte);
    app.start_text_edit("t".into(), "Un texte".into());
    taper(&mut app, &" qui s'allonge".repeat(10));
    assert_eq!(boite(&app, "t").width, 240.0);
}

/// **Une puce compte son retrait** : à la largeur qu'il prend, une liste coupe comme à la mesure.
#[test]
fn libre_197_une_puce_compte_son_retrait() {
    let mut app = texte_neuf();
    let liste = "- une puce dont la ligne est assez longue\n  - et une autre rangée dessous";
    taper(&mut app, liste);
    let largeur = boite(&app, "t").width;
    assert!(largeur < f64::from(LARGEUR_LIBRE), "{largeur}");
    assert_eq!(
        app.renderer
            .mises_en_page
            .de(
                (&app.renderer.typography, &app.renderer.math),
                liste,
                largeur as f32,
                crate::renderer::richtext::TextMode::Source
            )
            .line_count(),
        2,
        "deux rangées, aucune coupée"
    );
}

/// **Le double-clic sur le côté le libère** (comme dans Figma) : il reprend la largeur de son
/// texte, en un geste qu'un `Ctrl+Z` défait ; un simple clic sur la poignée ne change rien.
#[test]
fn libre_197_le_double_clic_sur_le_cote_le_libere() {
    let mut app = texte_neuf();
    taper(&mut app, "Un texte");
    app.commit_editing();
    render(&mut app);
    let naturelle = boite(&app, "t");
    press_handle(&mut app, naturelle, Handle::Right);
    drag_by(&mut app, -40.0, 0.0, 2);
    release(&mut app);
    let tiree = boite(&app, "t");
    assert!(!libre(&app, "t") && tiree.width < naturelle.width);
    assert!(
        tiree.height > naturelle.height,
        "serré, il passe à la ligne"
    );
    app.last_click = None;
    press_handle(&mut app, tiree, Handle::Right);
    release(&mut app);
    assert!(!libre(&app, "t"), "un simple clic ne libère pas");
    press_handle(&mut app, tiree, Handle::Right);
    release(&mut app);
    assert!(libre(&app, "t"), "le double-clic libère");
    assert_eq!(
        boite(&app, "t"),
        naturelle,
        "la largeur de son texte, et sa hauteur"
    );
    app.store.undo();
    assert!(
        !libre(&app, "t") && boite(&app, "t").width == tiree.width,
        "un Ctrl+Z"
    );
}

/// **POUSSER-198 — il écarte son voisin de droite** (fiche 198), sur le vrai `GlucoseApp` : un
/// texte libre qui s'élargit en écrivant pousse ce qu'il atteint à sa hauteur, l'écart gardé ;
/// le voisin ne descend pas ; effacer le ramène ; un `Ctrl+Z` rend tout.
#[test]
fn pousser_198_le_voisin_de_droite_s_ecarte_en_ecrivant() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let (typo, math) = (&app.renderer.typography, &app.renderer.math);
    let carte = crate::interactions::tools::text_card(typo, math, "t", 0.0, 0.0, "");
    let voisin = super::tests::text_card("voisin", 300.0, 0.0, 200.0, "Voisin");
    app.store.add_annotation(&board, carte);
    app.store.add_annotation(&board, voisin);
    let depart = boite(&app, "voisin");
    app.start_text_edit("t".into(), String::new());
    taper(&mut app, "Un");
    assert_eq!(boite(&app, "voisin"), depart, "étroit, il ne touche rien");
    taper(
        &mut app,
        " texte qui s'élargit bien au-delà de son voisin de droite",
    );
    let (t, v) = (boite(&app, "t"), boite(&app, "voisin"));
    assert!(t.right() > depart.left, "il l'a atteint : {t:?}");
    assert_eq!(v.top, depart.top, "le voisin ne descend pas");
    assert!(v.left >= t.right(), "il s'écarte : {v:?}, {t:?}");
    app.apply_text_command(Command::SelectAll, false);
    taper(&mut app, "Un");
    assert_eq!(boite(&app, "voisin"), depart, "effacer le ramène");
    taper(
        &mut app,
        " texte qui s'élargit bien au-delà de son voisin de droite",
    );
    app.commit_editing();
    app.store.undo();
    assert_eq!(boite(&app, "voisin"), depart, "un Ctrl+Z");
}

/// **POUSSER-198 — le double-clic qui libère écarte aussi** : rendu à la largeur de son texte, il
/// pousse le voisin qu'il atteint, dans le même geste qu'un `Ctrl+Z` défait.
#[test]
fn pousser_198_le_double_clic_qui_libere_ecarte_le_voisin() {
    let mut app = texte_neuf();
    taper(&mut app, "Un texte assez long pour dépasser son voisin");
    app.commit_editing();
    render(&mut app);
    let naturelle = boite(&app, "t");
    press_handle(&mut app, naturelle, Handle::Right);
    drag_by(&mut app, -150.0, 0.0, 2);
    release(&mut app);
    let tiree = boite(&app, "t");
    let board = app.store.project.active_board_id.clone();
    let x = tiree.right() + 40.0;
    let voisin = super::tests::text_card("voisin", x, tiree.top, 200.0, "Voisin");
    app.store.add_annotation(&board, voisin);
    app.store.select_annotation("t".into(), false);
    render(&mut app);
    let depart = boite(&app, "voisin");
    app.last_click = None;
    press_handle(&mut app, tiree, Handle::Right);
    release(&mut app);
    press_handle(&mut app, tiree, Handle::Right);
    release(&mut app);
    assert!(libre(&app, "t"), "le double-clic libère");
    let (t, v) = (boite(&app, "t"), boite(&app, "voisin"));
    assert!(t.right() > depart.left, "il l'a atteint : {t:?}");
    assert!(
        v.left >= t.right() && v.top == depart.top,
        "il s'écarte : {v:?}, {t:?}"
    );
    app.store.undo();
    assert_eq!(boite(&app, "voisin"), depart, "un Ctrl+Z");
}

/// **Tirer le bas d'un très long texte montre plus de lignes, à la hauteur demandée** : il ne se déroule pas d'un coup, et
/// ne descend pas sous une page.
#[test]
fn bug_363_tirer_le_bas_d_une_page_suit_la_main() {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let lignes: Vec<String> = (1..=900).map(|i| format!("- ligne {i}")).collect();
    let mut long = text_card("T1", 0.0, 0.0, LARGEUR_DE_LECTURE, &lignes.join("\n"));
    let page = hauteur_de_page(LARGEUR_DE_LECTURE);
    if let Annotation::Text { height, .. } = &mut long {
        *height = Some(page);
    }
    app.store.add_annotation(&board, long);
    if let Some(b) = app.store.active_board_mut() {
        b.viewport.scale = 0.25;
    }
    render(&mut app);
    for (pas, voulue) in [(200.0, page + 200.0), (-900.0, page)] {
        let ici = boite(&app, "T1");
        press_handle(&mut app, ici, Handle::Bottom);
        assert!(app.resize_session.is_some(), "la poignée basse existe");
        drag_by(&mut app, 0.0, pas, 4);
        release(&mut app);
        let h = boite(&app, "T1").height;
        assert!(
            (h - voulue).abs() < 1.0,
            "tirée de {pas} : {h}, voulu {voulue}"
        );
    }
}
