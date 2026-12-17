//! **Le vérificateur des agents tient dans le monde** (fiche 409, l'ordre du chef de 15 h 08) : il
//! remplace chaque courbe par sa ligne brisée **entière**, à la tolérance d'une unité du monde.
//! Avant la borne, une courbe posée par un agent à 10¹⁵ lui demandait des dizaines de millions de
//! points. Depuis, la porte refuse ce qui sort du monde, et la plus grande courbe qu'un agent puisse
//! poser coûte ce que la formule de Wang dit pour le monde entier — une loi, pas un nombre choisi.

use super::{appeler, args, board};
use crate::app::GlucoseApp;
use glucose_core::arrow::trace::{Morceau, Point};
use glucose_core::monde::MONDE;
use glucose_core::store::agents::TOLERANCE_DES_TRACES;
use glucose_core::store::Reglage;
use glucose_core::types::Annotation;

#[test]
fn monde_409_le_verificateur_ne_coute_jamais_plus_que_le_monde() {
    let mut app = GlucoseApp::new();
    // La porte refuse 10¹⁵, la règle dans le refus : le chemin du 177 ne passe plus.
    let refus = app
        .executer_pour_un_agent(
            "glucose_poser_texte",
            &args(r#"{"texte":"x","x":0,"y":1e15}"#),
        )
        .expect_err("hors du monde");
    assert!(refus.contains("hors du monde"), "{refus}");
    // Le plus loin qu'elle admet : deux nœuds au bord, reliés, la flèche courbée et coudée.
    let bord = MONDE - 1000.0;
    for (id, y) in [("haut", -bord), ("bas", bord)] {
        let pose = format!(r#"{{"id":"{id}","texte":"x","x":0,"y":{y}}}"#);
        appeler(&mut app, "glucose_poser_texte", &pose);
    }
    appeler(
        &mut app,
        "glucose_relier",
        r#"{"source":"haut","cible":"bas"}"#,
    );
    let tableau = board(&app);
    let fleche = (app
        .store
        .active_board()
        .expect("tableau")
        .annotations
        .iter())
    .find(|a| matches!(a, Annotation::Arrow { .. }))
    .expect("la flèche")
    .id()
    .to_string();
    let f = std::slice::from_ref(&fleche);
    app.store
        .regler_les_fleches(&tableau, f, Reglage::Courbe(true));
    app.store
        .insert_arrow_bend(&tableau, &fleche, 0, (bord, 0.0));
    let traces = app.store.traces_juges(&tableau).expect("les tracés");
    let (_, brisee) = traces
        .iter()
        .find(|(id, _)| *id == fleche)
        .expect("sa ligne");
    // La borne de la loi : deux morceaux (un coude), chacun au plus la cubique la plus courbée
    // du monde — ses points de contrôle aux coins opposés, en zigzag.
    let (a, b): (Point, Point) = ((-MONDE, -MONDE), (MONDE, MONDE));
    let pire = Morceau::Courbe {
        de: a,
        c1: b,
        c2: a,
        a: b,
    };
    let borne = 2 * pire.troncons(TOLERANCE_DES_TRACES) + 1;
    assert!(
        brisee.len() > 100,
        "l'épreuve serait aveugle : la flèche doit être courbe"
    );
    assert!(
        brisee.len() <= borne,
        "{} points pour la plus grande courbe du monde, contre {borne}",
        brisee.len()
    );
}

/// **Ce qu'une porte a ramené se dit à l'écran** : un document ouvert avec un nœud à 10²⁰ ; à la
/// première image, le message le dit, la borne dedans.
#[test]
fn monde_409_un_document_ramene_se_dit_a_l_ecran() {
    let mut app = GlucoseApp::new();
    let mut projet = app.store.project.clone();
    projet.boards[0]
        .annotations
        .push(Annotation::text("loin", 0.0, 1e20, "x"));
    app.adopter_le_projet(projet, crate::persist::adopter::Memoire::default());
    app.une_image_sans_fenetre((640, 400));
    let dit = app.ui.toast_message().unwrap_or_default().to_string();
    assert!(
        dit.contains("hors du monde") && dit.contains("8388608"),
        "{dit}"
    );
    assert!(app.store.ramenes_au_monde.is_empty(), "dit une fois");
}

/// **Un lot collé d'ailleurs qui sort du monde y est ramené avant d'entrer, et laissé à dire** :
/// une membrane de 10³⁰ × −500 dans le presse-papiers.
#[test]
fn monde_409_un_lot_colle_hors_du_monde_y_revient() {
    use crate::persist::disque::tests::{application, dossier};
    let mut app = application(&dossier("monde-409-collage"));
    let tableau = board(&app);
    let mut lot = glucose_core::types::Project::new("lot");
    let bulle = Annotation::membrane("m", 0.0, 0.0, 1e30, -500.0);
    lot.boards[0].annotations.push(bulle);
    let octets = glucose_core::persist::encode(&lot, &glucose_core::types::AssetStore::new(), 0);
    app.coller_ces_octets(&tableau, (0.0, 0.0), octets);
    app.suivre_les_echanges(true);
    assert_eq!(
        app.store.ramenes_au_monde.len(),
        1,
        "ramené, et laissé à dire"
    );
    let b = app.store.active_board().expect("tableau");
    let collee = (b.annotations.iter())
        .find(|a| matches!(a, Annotation::Membrane { .. }))
        .expect("la membrane collée");
    let r = collee.bounds();
    assert!(r.height == 500.0 && r.width <= 2.0 * MONDE, "{r:?}");
}

/// **🐞 182 — une boîte posée au bord ne dépasse pas du monde par sa taille** (fiche 418) : la
/// porte jugeait la coordonnée et la taille, pas leur somme. Un post-it de 600 posé à 100 du bord
/// en dépassait de 500, en silence, jusqu'à la prochaine ouverture qui l'y ramenait. Le bord du
/// monde est désormais un mur pour la place : le nœud glisse dedans, et l'IA reçoit sa vraie boîte.
#[test]
fn bug_182_une_boite_posee_au_bord_reste_dans_le_monde() {
    let mut app = GlucoseApp::new();
    let tableau = board(&app);
    let boite = |app: &GlucoseApp, id: &str| {
        (app.store.project.annotation(&tableau, id))
            .and_then(Annotation::rect)
            .expect("sa boîte")
    };
    let poser = |app: &mut GlucoseApp, id: &str, texte: &str, (x, y): (f64, f64), largeur: f64| {
        let pose = format!(
            r#"{{"id":"{id}","texte":"{texte}","x":{x},"y":{y},"largeur":{largeur},"post_it":true}}"#
        );
        appeler(app, "glucose_poser_texte", &pose);
    };
    // À droite et en bas, la taille seule dépasse : le nœud glisse en deçà.
    poser(&mut app, "droite", "x", (MONDE - 100.0, 0.0), 600.0);
    let b = boite(&app, "droite");
    assert!(
        b.right() <= MONDE && b.left > MONDE - 1000.0,
        "à droite : {b:?}"
    );
    poser(&mut app, "bas", "x", (0.0, MONDE - 10.0), 100.0);
    let b = boite(&app, "bas");
    assert!(
        b.bottom() <= MONDE && b.top > MONDE - 1000.0,
        "en bas : {b:?}"
    );
    // À gauche et en haut, un nœud collé au bord gêne une place plus proche dehors que dedans :
    // sans mur, la place la plus proche sortait du monde.
    let haut = "a\\n\\nb\\n\\nc\\n\\nd\\n\\ne\\n\\nf\\n\\ng\\n\\nh\\n\\ni\\n\\nj\\n\\nk\\n\\nl";
    poser(&mut app, "mur-gauche", haut, (-MONDE, 3000.0), 2000.0);
    poser(&mut app, "gauche", haut, (-MONDE + 10.0, 3000.0), 100.0);
    poser(&mut app, "mur-haut", haut, (5000.0, -MONDE), 300.0);
    let h = boite(&app, "mur-haut");
    poser(&mut app, "haut", "z", (5000.0, -MONDE + 10.0), 100.0);
    let (g, b) = (boite(&app, "gauche"), boite(&app, "haut"));
    assert!(
        h.height > 3.0 * b.height,
        "le nœud du haut gêne : {h:?} {b:?}"
    );
    assert!(g.left >= -MONDE, "à gauche : {g:?}");
    assert!(b.top >= -MONDE, "en haut : {b:?}");
    // Rien qu'une ouverture aurait à ramener.
    assert!(app.store.project.clone().ramener_au_monde().is_empty());
}
