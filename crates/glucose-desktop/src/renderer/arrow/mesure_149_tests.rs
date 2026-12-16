//! **🐞 149 — la mesure** (fiche 384) : sur une copie de son document, la caméra promenée ;
//! combien de flèches changent de tracé alors que rien n'a bougé au tableau, et de combien ; puis
//! ce que coûterait de router tout le tableau. Ignorée : elle lit le document que nomme
//! `GLUCOSE_MESURE_149` (`GLUCOSE_MESURE_ECHELLE`, 0,5 par défaut).

use crate::app::GlucoseApp;
use glucose_core::arrow::Noeuds;
use glucose_core::types::Viewport;
use std::collections::HashMap;
use std::time::Instant;

type Point = (f64, f64);
type Traces = HashMap<String, Vec<Point>>;
const ECRAN: (u32, u32) = (1920, 1080);

fn noeuds(app: &GlucoseApp, avec_la_memoire: bool) -> super::NoeudsDuRendu<'_> {
    super::NoeudsDuRendu {
        vues: &[],
        board: app.store.active_board().expect("un tableau"),
        index: Some(&app.renderer.spatial_hash),
        typographie: &app.renderer.typography,
        math: &app.renderer.math,
        contournement: avec_la_memoire.then(|| app.renderer.contournement()),
    }
}

/// Les tracés que la mémoire connaît, lus sans rien chercher ; une flèche jamais cherchée se lit
/// droite, et reste hors de la mesure.
fn traces_connus(app: &GlucoseApp) -> Traces {
    let board = app.store.active_board().expect("un tableau");
    (app.renderer.itineraires).sans_chercher(|| {
        (board.fleches())
            .filter_map(|f| {
                let p = glucose_core::arrow::path_with(f, noeuds(app, true))?;
                (p.len() > 2).then(|| (f.id().to_string(), p))
            })
            .collect()
    })
}

/// Les vues qui couvrent tout le tableau, à cette échelle.
fn vues_du_tableau(app: &GlucoseApp, echelle: f64) -> Vec<Viewport> {
    let board = app.store.active_board().expect("un tableau");
    let boites = glucose_core::arrow::boites_du_tableau(board);
    let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for r in boites.values() {
        (x0, y0) = (x0.min(r.left), y0.min(r.top));
        (x1, y1) = (x1.max(r.right()), y1.max(r.bottom()));
    }
    let (pw, ph) = (f64::from(ECRAN.0) / echelle, f64::from(ECRAN.1) / echelle);
    let mut vues = Vec::new();
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            vues.push(Viewport {
                x: -x * echelle,
                y: -y * echelle,
                scale: echelle,
            });
            x += pw;
        }
        y += ph;
    }
    vues
}

/// Chaque vue montrée, et ce qu'elle montre.
fn montrer(app: &mut GlucoseApp, vues: &[Viewport]) -> Vec<Traces> {
    let board = app.store.project.active_board_id.clone();
    (vues.iter())
        .map(|v| {
            app.store.set_viewport(&board, *v);
            app.une_image_sans_fenetre(ECRAN);
            // Le repos : le rattrapage hors image jusqu'au bout, le fond compris.
            while app.renderer.rattraper_les_itineraires(&app.store).is_some() {}
            traces_connus(app)
        })
        .collect()
}

fn comparer(premiers: &[Traces], seconds: &[Traces]) {
    let (mut lus, mut changes, mut pire) = (0, 0, 0.0_f64);
    let mut lesquelles = std::collections::BTreeSet::new();
    for (avant, apres) in premiers.iter().zip(seconds) {
        for (id, a) in avant {
            let Some(b) = apres.get(id) else { continue };
            lus += 1;
            if a != b {
                changes += 1;
                lesquelles.insert(id.clone());
                let e = (a.iter().zip(b)).map(|(p, q)| (p.0 - q.0).hypot(p.1 - q.1));
                pire = pire.max(e.fold(0.0, f64::max));
            }
        }
    }
    println!("{lus} lectures (flèche, vue) ; {changes} changées ; pire glissement {pire:.2}");
    println!("les flèches qui ont changé : {lesquelles:?}");
}

/// Ce que coûterait de router tout le tableau, flèche par flèche, et combien sont sur une voie.
fn cout_de_tout_router(app: &GlucoseApp) {
    let seul = noeuds(app, false);
    let vus = traces_connus(app);
    let mut durees: Vec<f64> = Vec::new();
    let mut sur_une_voie = 0;
    for f in seul.board.fleches() {
        let t = Instant::now();
        let p = glucose_core::arrow::path_with(f, &seul as &dyn Noeuds);
        durees.push(t.elapsed().as_secs_f64() * 1e3);
        if vus.get(f.id()).is_some_and(|v| Some(v) != p.as_ref()) {
            sur_une_voie += 1;
            println!("sur une voie : {}", f.id());
        }
    }
    durees.sort_by(f64::total_cmp);
    let rang = |q: f64| durees[((durees.len() - 1) as f64 * q) as usize];
    println!(
        "{} flèches connues, {sur_une_voie} sur une voie ; router tout : {:.2} ms, par flèche \
         médiane {:.3} ms, p99 {:.3} ms",
        vus.len(),
        durees.iter().sum::<f64>(),
        rang(0.5),
        rang(0.99)
    );
}

#[test]
#[ignore = "mesure du bug 149 sur une copie de son document : GLUCOSE_MESURE_149=<fichier>"]
fn mesure_149_la_camera_promenee() {
    let Ok(chemin) = std::env::var("GLUCOSE_MESURE_149") else {
        return;
    };
    let fichier = crate::persist::read_project_file(std::path::Path::new(&chemin)).expect("lu");
    let mut app = GlucoseApp::new();
    app.store.load_project(fichier.project);
    let echelle = (std::env::var("GLUCOSE_MESURE_ECHELLE").ok())
        .and_then(|e| e.parse().ok())
        .unwrap_or(0.5);
    let vues = vues_du_tableau(&app, echelle);
    println!("{} vues à l'échelle {echelle}", vues.len());
    let premiers = montrer(&mut app, &vues);
    let seconds = montrer(&mut app, &vues);
    comparer(&premiers, &seconds);
    cout_de_tout_router(&app);
    let board = app.store.project.active_board_id.clone();
    let t = Instant::now();
    let juges = app.store.traces_juges(&board).expect("les tracés");
    let ms = t.elapsed().as_secs_f64() * 1e3;
    println!("le contrôleur : {ms:.2} ms pour {} flèches", juges.len());
}
