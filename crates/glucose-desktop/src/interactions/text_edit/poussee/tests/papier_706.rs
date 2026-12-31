//! **Un post-it grandit pendant qu'on écrit** (536, fiche 706), et garde la taille qu'une main lui donne.

use super::{app, boite, l_ecart_est_garde, taper, text_card, GlucoseApp, Rect, ECART};
use crate::dock::molette::cran;
use crate::interactions::text_edit::keys::Command;
use crate::renderer::card::defile::Fenetre;
use crate::renderer::card::signe::{etiquettes, Cote};
use crate::renderer::card::CardLayout;
use glucose_core::types::Annotation;

/// Un post-it de 160 × `hauteur`, un voisin `ECART` dessous.
fn pose(hauteur: f64, texte: &str) -> GlucoseApp {
    let mut app = app();
    let board = app.store.project.active_board_id.clone();
    let mut p = Annotation::sticky("t", 30.0, 42.0, texte);
    if let Annotation::Sticky { width, height, .. } = &mut p {
        (*width, *height) = (Some(160.0), Some(hauteur));
    }
    app.store.add_annotation(&board, p);
    let bas = boite(&app, "t").bottom();
    app.store.add_annotation(
        &board,
        text_card("dessous", 30.0, bas + ECART, 240.0, "voisin"),
    );
    app
}

fn montre(app: &GlucoseApp) -> CardLayout {
    let b = &app.store.project.active_board_id;
    let ann = app.store.project.annotation(b, "t").expect("le post-it");
    let edition = app.editing_session.as_ref();
    (app.renderer.mise_en_place(ann, edition)).expect("un post-it se montre")
}

fn fenetre(app: &GlucoseApp) -> Fenetre {
    montre(app).fenetre
}

/// Ouvre le post-it sur ce que le document en dit, curseur au bout.
fn ouvrir(app: &mut GlucoseApp) {
    let b = app.store.project.active_board_id.clone();
    let la = (app.store.project.annotation(&b, "t")).and_then(|a| a.own_text());
    let la = la.unwrap_or_default().to_string();
    app.start_text_edit("t".into(), la);
}

/// Rouvre, remplace tout, valide.
fn recrire(app: &mut GlucoseApp, texte: &str) {
    ouvrir(app);
    app.apply_text_command(Command::SelectAll, false);
    taper(app, texte);
    app.commit_editing();
}

fn huit() -> String {
    let lignes: Vec<String> = (1..=8).map(|i| format!("ligne {i}")).collect();
    lignes.join("\n")
}

/// **À la sixième ligne, ce qu'on tapait disparaissait, et le curseur avec.** Il grandit vers le bas, son voisin
/// s'écarte, et toute la saisie se défait d'un `Ctrl+Z`.
#[test]
fn bug_536_un_post_it_grandit_pendant_qu_on_ecrit() {
    let mut app = pose(120.0, "une");
    let (depart, voisin) = (boite(&app, "t"), boite(&app, "dessous"));
    let entrees = app.store.undo_depth();
    ouvrir(&mut app);
    for i in 2..=12 {
        taper(&mut app, &format!("\nligne {i}"));
        assert!(!fenetre(&app).coupee(), "ligne {i} : {:?}", fenetre(&app));
        assert!(l_ecart_est_garde(&app), "ligne {i}");
        if i <= 5 {
            assert_eq!(boite(&app, "t"), depart, "cinq lignes y tiennent");
        }
    }
    let grand = boite(&app, "t");
    assert!(grand.height > depart.height && grand.top == depart.top);
    app.commit_editing();
    assert_eq!(boite(&app, "t"), grand, "valider ne bouge rien");
    assert_eq!(app.store.undo_depth(), entrees + 1, "une saisie = un geste");
    assert!(app.store.undo());
    assert_eq!((boite(&app, "t"), boite(&app, "dessous")), (depart, voisin));
}

/// **Une main l'a fait plus petit que son texte : il garde sa taille**, défile pour garder la ligne qu'on tape, et dit
/// combien sont cachées.
#[test]
fn bug_536_reduit_a_la_main_il_garde_sa_taille_et_defile() {
    let mut app = pose(60.0, &huit());
    let depart = boite(&app, "t");
    assert_eq!(fenetre(&app).cachees_en_bas(), 6);
    ouvrir(&mut app);
    for i in 9..=14 {
        taper(&mut app, &format!("\nligne {i}"));
        let f = fenetre(&app);
        assert_eq!(boite(&app, "t"), depart, "ligne {i}");
        assert!(f.coupee() && f.montre(f.lignes - 1), "ligne {i} : {f:?}");
        assert_eq!(f.cachees_en_haut(), i - 2);
    }
    app.commit_editing();
    assert_eq!(boite(&app, "t"), depart);
}

/// 🐞 373, pour un post-it : raccourci une autre fois, il rend ce que la frappe lui avait donné, jamais plus que ce
/// qu'une main a choisi.
#[test]
fn bug_536_raccourci_plus_tard_il_revient_a_sa_taille() {
    let mut app = pose(120.0, "une");
    let (depart, voisin) = (boite(&app, "t"), boite(&app, "dessous"));
    recrire(&mut app, &format!("{}\n{}", huit(), huit()));
    assert!(boite(&app, "t").height > 200.0);
    recrire(&mut app, "une");
    assert_eq!((boite(&app, "t"), boite(&app, "dessous")), (depart, voisin));
    let tire = Rect {
        height: 200.0,
        ..depart
    };
    let b = app.store.project.active_board_id.clone();
    app.store.begin_live_edit();
    app.store.set_annotation_rect(&b, "t", tire);
    app.store.end_live_edit();
    recrire(&mut app, &format!("{}\n{}", huit(), huit()));
    recrire(&mut app, "une");
    assert_eq!(boite(&app, "t").height, 200.0, "la taille de la main");
}

/// **La molette, l'étiquette et le clic d'une carte serrée valent pour un post-it.**
#[test]
fn bug_536_un_post_it_serre_defile_comme_une_carte() {
    let mut app = pose(60.0, &huit());
    app.store.clear_selection();
    app.ui.noeud_survole = Some("t".into());
    assert!(!app.molette_sur_un_texte_serre(cran(-1.0)), "pas choisi");
    app.store.selected_annotation_ids.push("t".into());
    assert!(app.molette_sur_un_texte_serre(cran(-1.0)));
    assert_eq!(fenetre(&app).premiere, 3);
    let (t, layout) = (boite(&app, "t"), montre(&app));
    let (_, _, (x, y, l, h)) = (etiquettes(&layout).into_iter())
        .find(|e| e.0 == Cote::Bas)
        .expect("l'étiquette du bas");
    let la = (
        t.left + f64::from(x + l / 2.0),
        t.top + f64::from(y + h / 2.0),
    );
    assert!(app.toucher_l_etiquette("t", la), "une page plus bas");
    assert_eq!(fenetre(&app).premiere, 5);
    // Le clic vise la ligne qu'on voit.
    ouvrir(&mut app);
    let f = fenetre(&app);
    let premiere = (t.left + 14.0, t.top + 10.0 + 8.0);
    let octet = app.offset_under(app.store.viewport().vers_l_ecran(premiere));
    let (mise, _) = app.editing_layout().expect("en saisie");
    let rang = crate::renderer::richtext::hit::line_of_offset(&mise, octet.expect("dans le texte"));
    assert_eq!(rang, f.premiere, "{f:?}");
}
