//! 🐞 481 — un geste d'IA qui touche de longs textes ne fige plus l'image : ses mesures se font sur un
//! fil, et l'appel se rejoue.

use super::{app_et_boite, appeler, en_erreur, existe};
use crate::agents::toujours::Toujours;
use crate::agents::Boite;
use crate::app::GlucoseApp;
use crate::interactions::resize::tests::text_card;
use crate::renderer::card::text_card_fit_height;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

const COMBIEN: usize = 75;

fn long(i: usize) -> String {
    format!("## Note {i}\n\nUne phrase **longue**, comme en écrit une IA qui relit du `code`. ")
        .repeat(60)
}

/// Un tableau de longs textes déjà mesurés, où l'agent a l'accord, et dont la boucle tourne pendant les mesures.
fn de_longs_textes() -> (GlucoseApp, Boite) {
    let (mut app, boite) = app_et_boite();
    let b = app.store.project.active_board_id.clone();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        b.images.clear();
    }
    for i in 0..COMBIEN {
        let x = i as f64 * 700.0;
        (app.store).add_annotation(&b, text_card(&format!("t{i}"), x, 0.0, 240.0, &long(i)));
    }
    app.fit_all_text_cards();
    app.lancement.agents.accords.insert("nova".into(), true);
    app.lancement.agents.toujours = Toujours::default();
    fini(
        &mut app,
        &appeler(&boite, "nova", "glucose_lire", r#"{"ids":["t0"]}"#),
    );
    app.lancement.agents.mesures.sans_attendre = true;
    app.renderer.mises_en_page.mesures.set(0);
    (app, boite)
}

/// **La mesure reste en route** jusqu'à [`les_mesures_arrivent`] : ce qui se passe pendant ne dépend pas de la machine.
fn les_mesures_se_font_attendre(app: &mut GlucoseApp) {
    app.lancement.agents.mesures.retenues = true;
}

/// Le tour suivant attend la mesure, et la reçoit.
fn les_mesures_arrivent(app: &mut GlucoseApp) {
    let mesures = &mut app.lancement.agents.mesures;
    (mesures.retenues, mesures.sans_attendre) = (false, false);
}

/// Fait tourner la boucle jusqu'à la réponse ; rend la réponse et le plus long de ses tours, en millisecondes.
fn fini(app: &mut GlucoseApp, reponse: &Receiver<String>) -> (String, f64) {
    let (debut, mut pire) = (Instant::now(), 0.0_f64);
    loop {
        let tour = Instant::now();
        app.suivre_les_agents();
        pire = pire.max(tour.elapsed().as_secs_f64() * 1e3);
        if let Ok(ligne) = reponse.try_recv() {
            assert!(!en_erreur(&ligne), "{ligne}");
            return (ligne, pire);
        }
        assert!(debut.elapsed() < Duration::from_secs(60), "aucune réponse");
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn elargir() -> String {
    let tous: Vec<String> = (0..COMBIEN)
        .map(|i| format!(r#"{{"id":"t{i}","largeur":600}}"#))
        .collect();
    format!(r#"{{"noeuds":[{}]}}"#, tous.join(","))
}

fn boite_de(app: &GlucoseApp, id: &str) -> glucose_core::geometry::Rect {
    let b = &app.store.project.active_board_id;
    (app.store.project.annotation(b, id))
        .expect("le texte")
        .bounds()
}

#[test]
fn bug_481_elargir_75_longs_textes_ne_mesure_rien_sur_le_fil_de_l_image() {
    let (mut app, boite) = de_longs_textes();
    let gestes = app.store.undo_depth();
    let reponse = appeler(&boite, "nova", "glucose_deplacer", &elargir());
    les_mesures_se_font_attendre(&mut app);
    app.suivre_les_agents();
    assert!(reponse.try_recv().is_err(), "il attend ses mesures");
    assert_eq!(app.store.undo_depth(), gestes, "et n'a rien écrit");
    assert_eq!(boite_de(&app, "t7").width, 240.0);
    app.lancement.agents.mesures.retenues = false;

    let (_, pire) = fini(&mut app, &reponse);
    let (_, apres) = fini(&mut app, &appeler(&boite, "nova", "glucose_lire", "{}"));
    println!("le plus long tour : {pire:.1} ms ; la lecture d'après : {apres:.1} ms");
    assert_eq!(
        app.renderer.mises_en_page.mesures.get(),
        0,
        "mesurés sur le fil de l'image"
    );
    assert_eq!(app.store.undo_depth(), gestes + 1, "un seul geste");
    for i in [0, 7, COMBIEN - 1] {
        let r = &app.renderer;
        let voulue = text_card_fit_height(&r.typography, &r.math, &long(i), 600.0);
        let la = boite_de(&app, &format!("t{i}"));
        assert_eq!((la.width, la.height), (600.0, voulue));
    }
}

#[test]
fn bug_481_un_texte_allonge_ne_s_allonge_qu_une_fois() {
    let (mut app, boite) = de_longs_textes();
    let gestes = app.store.undo_depth();
    let ajout = r#"{"id":"t3","texte":"Une fin.","ajouter":true}"#;
    let (_, _) = fini(&mut app, &appeler(&boite, "nova", "glucose_ecrire", ajout));
    let b = app.store.project.active_board_id.clone();
    let dit = app
        .store
        .project
        .annotation(&b, "t3")
        .and_then(|a| a.own_text());
    assert_eq!(dit.expect("un texte").matches("Une fin.").count(), 1);
    assert_eq!(app.store.undo_depth(), gestes + 1);
    assert_eq!(app.renderer.mises_en_page.mesures.get(), 0);
}

/// Celui qui l'attendait s'en va pendant la mesure : rien ne se fait, et il le sait (SORT-1).
#[test]
fn bug_481_abandonne_pendant_la_mesure_il_ne_se_fait_pas() {
    let (mut app, boite) = de_longs_textes();
    let neuf = format!(r#"{{"id":"neuf","texte":"{}"}}"#, "Un mot. ".repeat(50));
    let _reponse = appeler(&boite, "nova", "glucose_poser_texte", &neuf);
    les_mesures_se_font_attendre(&mut app);
    app.suivre_les_agents();
    let d = app.lancement.agents.attente.front().expect("il attend");
    let dit = d.sort.abandonner(&d.appel);
    assert!(dit.contains("Elle n'est pas faite"), "{dit}");
    les_mesures_arrivent(&mut app);
    app.suivre_les_agents();
    app.suivre_les_agents();
    assert!(!existe(&app, "neuf"), "posé à l'insu de l'IA");
}

/// La main a pris un nœud pendant la mesure : l'appel attend son relâchement (AGENT-1).
#[test]
fn bug_481_un_geste_ouvert_pendant_la_mesure_le_fait_attendre() {
    let (mut app, boite) = de_longs_textes();
    let neuf = format!(r#"{{"id":"neuf","texte":"{}"}}"#, "Un mot. ".repeat(50));
    let reponse = appeler(&boite, "nova", "glucose_poser_texte", &neuf);
    les_mesures_se_font_attendre(&mut app);
    app.suivre_les_agents();
    app.store.begin_live_edit();
    les_mesures_arrivent(&mut app);
    app.suivre_les_agents();
    assert!(!existe(&app, "neuf") && reponse.try_recv().is_err());
    app.store.end_live_edit();
    fini(&mut app, &reponse);
    assert!(existe(&app, "neuf"));
}

/// Il ouvre un autre document pendant la mesure : l'appel visait l'ancien. Il ne s'écrit pas dans le neuf, et l'IA le sait.
#[test]
fn bug_481_un_autre_document_ouvert_pendant_la_mesure_ne_le_recoit_pas() {
    let (mut app, boite) = de_longs_textes();
    let neuf = format!(r#"{{"id":"neuf","texte":"{}"}}"#, "Un mot. ".repeat(50));
    let reponse = appeler(&boite, "nova", "glucose_poser_texte", &neuf);
    les_mesures_se_font_attendre(&mut app);
    app.suivre_les_agents();
    assert!(reponse.try_recv().is_err(), "il attend sa mesure");
    app.quitter_le_document();
    les_mesures_arrivent(&mut app);
    app.suivre_les_agents();
    let dit = reponse.try_recv().expect("elle a sa réponse");
    assert!(
        en_erreur(&dit) && dit.contains("un autre document"),
        "{dit}"
    );
    assert!(!existe(&app, "neuf"), "posé dans le document d'après");
}
