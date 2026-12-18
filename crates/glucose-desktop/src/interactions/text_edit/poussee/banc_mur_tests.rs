//! **Le banc du mur** (🐞 182, la demande du chef du 18/12 à 7 h 58, fiche 424) : ce que coûte une
//! ligne tapée contre un mur sur un grand tableau, contre une ligne tapée loin de tout mur ; et ce
//! que la poignée paie de plus pour connaître le bord du monde. Non gardé (un temps dépend de la
//! machine) : `bash outils/borne.sh nix develop -c cargo test -p glucose-desktop --lib banc_mur --
//! --ignored --nocapture`.

use crate::app::GlucoseApp;
use crate::interactions::resize::tests::text_card;
use crate::interactions::text_edit::keys::Command;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, BoardImage};
use std::time::Instant;

/// Dix mille cartes en grille, à droite de l'origine ; une carte « t » d'une ligne en (0, 0) ; une
/// photo verrouillée sous elle (`mur`) ou loin de tout.
fn grand_tableau(mur: bool) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let board = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
    }
    for k in 0..10_000_u32 {
        let (c, r) = (f64::from(k % 100), f64::from(k / 100));
        let id = format!("n{k}");
        (app.store).add_annotation(
            &board,
            text_card(
                &id,
                1_000.0 + 260.0 * c,
                -5_000.0 + 100.0 * r,
                200.0,
                "voisin",
            ),
        );
    }
    (app.store).add_annotation(&board, text_card("t", 0.0, 0.0, 240.0, "une ligne"));
    app.fit_text_card_height("t");
    let bas = boite(&app, "t").bottom();
    let y = if mur { bas + 60.0 } else { 50_000.0 };
    let mut p = BoardImage::new("mur", 200.0, y + 50.0, 400.0, 100.0);
    p.locked = true;
    app.store.add_image(&board, p);
    app.renderer.sync_spatial_index(&app.store);
    app
}

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    (app.store.active_board())
        .and_then(|b| b.annotations.iter().find(|a| a.id() == id))
        .and_then(Annotation::rect)
        .expect("une boîte")
}

fn centiles(nom: &str, mut v: Vec<f64>) {
    v.sort_by(f64::total_cmp);
    println!(
        "banc mur — {nom} : médiane {:.3} ms, p99 {:.3} ms, max {:.3} ms ({} mesures)",
        v[v.len() / 2],
        v[v.len() * 99 / 100],
        v[v.len() - 1],
        v.len()
    );
}

/// Soixante lignes tapées, puis une lettre de plus sur chaque ligne : le temps de chaque frappe.
fn taper_des_lignes(mur: bool) -> (Vec<f64>, Vec<f64>, Rect, Rect) {
    let mut app = grand_tableau(mur);
    let depart = boite(&app, "t");
    app.start_text_edit("t".into(), "une ligne".into());
    let (mut lignes, mut lettres) = (Vec::new(), Vec::new());
    for i in 2..=61 {
        let t = Instant::now();
        app.apply_text_command(Command::Insert(format!("\nligne {i}")), false);
        lignes.push(t.elapsed().as_secs_f64() * 1e3);
        let t = Instant::now();
        app.apply_text_command(Command::Insert("x".into()), false);
        lettres.push(t.elapsed().as_secs_f64() * 1e3);
    }
    let fin = boite(&app, "t");
    app.commit_editing();
    (lignes, lettres, depart, fin)
}

#[test]
#[ignore = "mesure un temps : sensible à la charge de la machine"]
fn banc_mur_une_ligne_tapee_contre_un_mur_sur_dix_mille_noeuds() {
    for mur in [false, true] {
        let (lignes, lettres, depart, fin) = taper_des_lignes(mur);
        let cas = if mur {
            "contre le mur"
        } else {
            "loin de tout mur"
        };
        if mur {
            assert!(fin.top < depart.top, "le cas n'est pas exercé : {fin:?}");
        }
        centiles(&format!("{cas}, une ligne"), lignes);
        centiles(&format!("{cas}, une lettre"), lettres);
    }
    // La poignée : ce qu'elle paie de plus à chaque mouvement, la borne du monde sans photo.
    let app = grand_tableau(false);
    let board = app.store.project.active_board_id.clone();
    let t0 = boite(&app, "t");
    let mut borne = Vec::new();
    for i in 1..=200 {
        let neuve = Rect::new(t0.left, t0.top, t0.width + f64::from(i), t0.height);
        let t = Instant::now();
        let r = app.store.borner_au_mur(&board, &[], "t", neuve);
        borne.push(t.elapsed().as_secs_f64() * 1e3);
        assert_eq!(r, neuve, "rien ne bute");
    }
    centiles("la poignée, la borne d'un mouvement", borne);
}
