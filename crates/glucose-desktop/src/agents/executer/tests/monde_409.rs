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
