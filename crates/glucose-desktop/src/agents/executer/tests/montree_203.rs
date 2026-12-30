//! **Ce qu'un agent lit d'un texte est ce que l'humain voit** (🐞 203, fiche 442) : un texte plafonné
//! par une photo verrouillée se montre en entier dès qu'elle s'en va, sans que sa boîte enregistrée
//! change. La porte dit la hauteur montrée, et ne pose ni ne déplace rien dessous.

use super::{appeler, board, nombre};
use crate::agents::json::Json;
use crate::app::GlucoseApp;
use crate::interactions::resize::tests::text_card;
use glucose_core::geometry::Rect;
use glucose_core::types::{Annotation, BoardImage};

/// La hauteur que la photo laissait au texte.
const PLAFONNEE: f64 = 120.0;

/// Trente paragraphes « t » dans 200 × 120, et la photo verrouillée « mur » 30 plus bas.
fn un_texte_plafonne() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = board(&app);
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    let long: Vec<String> = (1..=30).map(|i| format!("ligne {i}")).collect();
    let mut t = text_card("t", 0.0, 0.0, 200.0, &long.join("\n\n"));
    if let Annotation::Text { height, .. } = &mut t {
        *height = Some(PLAFONNEE);
    }
    app.store.add_annotation(&b, t);
    let mut mur = BoardImage::new("mur", 100.0, PLAFONNEE + 80.0, 400.0, 100.0);
    mur.locked = true;
    app.store.add_image(&b, mur);
    app
}

/// La boîte que la porte dit de `id`.
fn dite(app: &mut GlucoseApp, id: &str) -> Rect {
    let lu = appeler(app, "glucose_lire", &format!(r#"{{"ids":["{id}"]}}"#));
    let noeuds = lu.get("noeuds").and_then(Json::as_liste).expect("noeuds");
    let n = |c: &str| nombre(&noeuds[0], &["boite", c]);
    Rect::new(n("x"), n("y"), n("largeur"), n("hauteur"))
}

/// La boîte que le dessin montre du texte « t ».
fn montree(app: &GlucoseApp) -> Rect {
    let r = &app.renderer;
    let tableau = app.store.active_board().expect("le tableau");
    let murs = glucose_core::store::pousser::murs_du_tableau(tableau);
    let t = (tableau.annotations.iter().find(|a| a.id() == "t")).expect("le texte");
    let polices = (&r.typography, &r.math, &r.mises_en_page);
    crate::renderer::card::boite_montree(polices, t, None, &murs).expect("un texte")
}

fn photo_retiree() -> GlucoseApp {
    let mut app = un_texte_plafonne();
    assert_eq!(dite(&mut app, "t").height, PLAFONNEE, "la photo l'arrête");
    appeler(&mut app, "glucose_retirer", r#"{"ids":["mur"]}"#);
    app
}

#[test]
fn bug_203_la_porte_dit_la_hauteur_que_l_humain_voit() {
    let mut app = photo_retiree();
    let (dit, vu) = (dite(&mut app, "t"), montree(&app));
    assert!(
        vu.height > 4.0 * PLAFONNEE,
        "le cas n'est pas exercé : {vu:?}"
    );
    assert!((dit.height - vu.height).abs() < 0.01, "{dit:?} pour {vu:?}");
    assert!(app.store.undo(), "la photo revient");
    assert_eq!(dite(&mut app, "t").height, PLAFONNEE, "et l'arrête encore");
}

#[test]
fn bug_203_une_ia_ne_pose_rien_sous_un_texte_grandi() {
    let mut app = photo_retiree();
    let vu = montree(&app);
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"pose","texte":"Dessous.","x":0,"y":300}"#,
    );
    let pose = dite(&mut app, "pose");
    assert!(
        !pose.overlaps(vu),
        "posé sous le texte : {pose:?} sur {vu:?}"
    );
}

/// Le texte grandi lui-même se déplace à la taille qu'il montre : il ne recouvre pas un voisin que
/// sa boîte enregistrée aurait évité.
#[test]
fn bug_203_un_texte_grandi_se_deplace_a_sa_taille_montree() {
    let mut app = photo_retiree();
    appeler(
        &mut app,
        "glucose_poser_texte",
        r#"{"id":"voisin","texte":"Voisin.","x":2000,"y":300}"#,
    );
    appeler(&mut app, "glucose_deplacer", r#"{"id":"t","x":2000,"y":0}"#);
    let (t, voisin) = (dite(&mut app, "t"), dite(&mut app, "voisin"));
    assert!(t.left > 1000.0, "il a bougé : {t:?}");
    assert!(!t.overlaps(voisin), "{t:?} sur {voisin:?}");
}

/// **Ce que coûte la pose des hauteurs, par ordre**, sur un document qu'on vient d'ouvrir (🐞 206) :
/// 10 000 textes différents, 25 murs.
/// `cargo test --release -p glucose-desktop --lib -- --ignored --nocapture mesure_203`.
#[test]
#[ignore = "une mesure, en version optimisée"]
fn mesure_203_le_cout_par_ordre() {
    let mut app = GlucoseApp::new();
    let b = board(&app);
    for i in 0..10_000_u32 {
        let (x, y) = (f64::from(i % 100) * 300.0, f64::from(i / 100) * 200.0);
        let texte =
            format!("Le texte {i}, long de quelques lignes, **gras** et simple. ").repeat(3);
        let id = format!("t{i}");
        (app.store).add_annotation(&b, text_card(&id, x, y, 240.0, &texte));
    }
    for i in 0..25_u32 {
        let mut mur = BoardImage::new(format!("m{i}"), f64::from(i) * 1200.0, 500.0, 200.0, 50.0);
        mur.locked = true;
        app.store.add_image(&b, mur);
    }
    let d = std::time::Instant::now();
    app.fit_all_text_cards();
    let ouverture = d.elapsed().as_secs_f64() * 1e3;
    let mut temps: Vec<f64> = (0..101)
        .map(|_| {
            // Une image passe entre deux ordres : elle oublie les mises en page hors de l'écran.
            app.renderer.mises_en_page.nouvelle_image();
            app.renderer.mises_en_page.nouvelle_image();
            let d = std::time::Instant::now();
            app.poser_les_hauteurs_montrees(&b).expect("mesurées");
            d.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    let premiere = temps.remove(0);
    temps.sort_by(f64::total_cmp);
    let d = std::time::Instant::now();
    appeler(&mut app, "glucose_lire", r#"{"ids":["t5"]}"#);
    let lire = d.elapsed().as_secs_f64() * 1e3;
    println!(
        "ouverture {ouverture:.2} ms, premier ordre {premiere:.2} ms, médiane {:.2} ms, p99 {:.2} ms ; un glucose_lire entier {lire:.2} ms",
        temps[50], temps[98]
    );
}
