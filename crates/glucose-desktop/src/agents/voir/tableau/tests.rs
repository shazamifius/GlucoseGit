//! MCP-VOIR-2 — une IA voit un tableau, ou une membrane (fiche 593).

use super::*;
use crate::agents::protocole::Appel;
use glucose_core::geometry::Rect;
use glucose_core::types::Annotation;
use std::sync::mpsc::channel;
use std::time::Duration;

/// Un post-it rouge loin à droite, un autre bleu dans une membrane.
fn app() -> GlucoseApp {
    let mut app = GlucoseApp::new();
    let b = app.store.project.active_board_id.clone();
    app.store.remove_annotations(&b, &["welcome-card"]);
    app.store
        .add_annotation(&b, Annotation::membrane("m", 0.0, 0.0, 1000.0, 800.0));
    for (id, x, couleur) in [("bleu", 300.0, "#0000ff"), ("rouge", 6000.0, "#ff0000")] {
        app.store
            .add_annotation(&b, Annotation::sticky(id, x, 300.0, ""));
        app.store.colorer(&b, &[id.to_string()], Some(couleur));
    }
    app
}

/// Ce que l'outil répond, lu comme un modèle le lit : ce que l'image montre, et elle.
fn voir(app: &mut GlucoseApp, arguments: &str) -> Result<(Json, image::RgbImage), String> {
    let (envoi, recue) = channel();
    let reste = app.servir_a_part(Demande {
        appel: Appel {
            id: Json::Nombre(1.0),
            nom: "glucose_voir".into(),
            arguments: Json::lire(arguments).expect("JSON"),
            client: "une IA".into(),
            moderne: true,
            portee: Default::default(),
        },
        reponse: envoi,
        cle: None,
        sort: Default::default(),
    });
    assert!(reste.is_none(), "servie à part");
    let ligne = recue
        .recv_timeout(Duration::from_secs(60))
        .expect("répondu");
    let r = Json::lire(&ligne).expect("JSON");
    let contenu = r.get("result").and_then(|r| r.get("content"));
    let contenu = contenu.and_then(Json::as_liste).expect("un contenu");
    let texte = contenu[0].get("text").and_then(Json::as_str).expect("dit");
    let Some(image) = contenu.get(1) else {
        return Err(texte.to_string());
    };
    let data = image
        .get("data")
        .and_then(Json::as_str)
        .expect("ses octets");
    let png = glucose_core::encodage::base64(data).expect("du base64");
    let lue = image::load_from_memory(&png).expect("une PNG").to_rgb8();
    Ok((Json::lire(texte).expect("JSON"), lue))
}

fn n(j: &Json, chemin: &[&str]) -> f64 {
    let la = chemin.iter().try_fold(j, |j, c| j.get(c));
    la.and_then(Json::as_f64).expect("un nombre")
}

/// Ce que montre l'image au centre de cette boîte du canevas, retrouvé par ce que la réponse dit.
fn la(dit: &Json, image: &image::RgbImage, boite: Rect) -> [u8; 3] {
    let (c, e) = (boite.center(), n(dit, &["pixels_par_unite"]));
    let x = (c.x - n(dit, &["montre", "x"])) * e;
    let y = (c.y - n(dit, &["montre", "y"])) * e;
    image.get_pixel(x as u32, y as u32).0
}

fn boite(app: &GlucoseApp, id: &str) -> Rect {
    let b = &app.store.project.active_board_id;
    app.store.project.annotation(b, id).expect(id).bounds()
}

fn rouge([r, g, b]: [u8; 3]) -> bool {
    r > 120 && g < 90 && b < 90
}

fn bleu([r, g, b]: [u8; 3]) -> bool {
    b > 120 && r < 90 && g < 90
}

/// **Le tableau entier, et de quoi retrouver chaque nœud** ; sa sélection et son document ne bougent pas.
#[test]
fn mcp_voir_593_le_tableau_entier() {
    let mut app = app();
    app.store.select_annotation("rouge".into(), false);
    let avant = app.store.project.clone();
    let (dit, image) = voir(&mut app, "{}").expect("vu");
    assert_eq!(n(&dit, &["largeur"]) as u32, image.width());
    assert_eq!(n(&dit, &["hauteur"]) as u32, image.height());
    assert!(image.width() <= 1568, "{}", image.width());
    assert!(rouge(la(&dit, &image, boite(&app, "rouge"))));
    assert!(bleu(la(&dit, &image, boite(&app, "bleu"))));
    assert_eq!(app.store.project, avant);
    assert_eq!(app.store.selected_annotation_ids, ["rouge"]);
    let (_, petite) = voir(&mut app, r#"{"cote":300}"#).expect("vu");
    assert_eq!(petite.width().max(petite.height()), 300);
}

/// **Une membrane seule** : ce qu'elle porte, de plus près, et rien du reste.
#[test]
fn mcp_voir_593_une_membrane() {
    let mut app = app();
    let (tout, _) = voir(&mut app, "{}").expect("vu");
    let (dit, image) = voir(&mut app, r#"{"dans":"m"}"#).expect("vue");
    assert!(bleu(la(&dit, &image, boite(&app, "bleu"))));
    assert!(n(&dit, &["pixels_par_unite"]) > 3.0 * n(&tout, &["pixels_par_unite"]));
    assert!(!image.pixels().any(|p| rouge(p.0)), "le rouge n'y est pas");
}

/// Ce qui ne se montre pas se dit.
#[test]
fn mcp_voir_593_ce_qui_ne_se_montre_pas() {
    let mut app = app();
    for (a, dit) in [
        (r#"{"dans":"bleu"}"#, "membrane"),
        (r#"{"dans":"rien"}"#, "membrane"),
        (r#"{"tableau":"rien"}"#, "vide"),
    ] {
        let e = voir(&mut app, a).expect_err(a);
        assert!(e.contains(dit), "{a} : {e}");
    }
}
