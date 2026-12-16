//! **🐞 149 — le banc du fond** (fiche 384) : ce que coûte de connaître toutes les flèches.
//!
//! Un tableau de la taille de la carte de Wikipédia (100 membranes, 1 128 flèches), plus
//! `GLUCOSE_BANC_149_REMPLISSAGE` nœuds loin de tout (vers les dix millions) ; la tranche du vrai
//! lancement. Mesure, à l'ouverture puis après un geste : chaque tranche du rattrapage (médiane,
//! p99, pire), leur nombre, la durée du fond entier (le réveil ne dort pas entre deux tranches :
//! c'est aussi le temps du glissement unique), la mémoire résidente qu'il ajoute, et combien de
//! flèches de l'écran glissent quand le fond est payé, de combien.
//!
//! ```text
//! GLUCOSE_BANC_149=1 [GLUCOSE_BANC_149_REMPLISSAGE=n] cargo test --release -p glucose-desktop \
//!     --lib banc_149 -- --ignored --nocapture
//! ```

use crate::app::GlucoseApp;
use glucose_core::types::{Annotation, Viewport};
use std::collections::HashMap;
use std::time::Instant;

type Point = (f64, f64);
const ECRAN: (u32, u32) = (1920, 1080);
const COTE: usize = 10;
const PAR_MEMBRANE: usize = 12;
const FLECHES: usize = 1128;
const MEMBRANE: (f64, f64) = (1200.0, 900.0);
/// La tranche du vrai lancement (`demarrage.rs`).
const TRANCHE: std::time::Duration =
    crate::cadence::BUDGET_TOTAL.saturating_sub(crate::cadence::MARGE);

/// Un générateur déterministe (xorshift) : le même tableau à chaque passage.
struct Hasard(u64);
impl Hasard {
    fn sous(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn texte(id: String, (x, y): Point, membrane: Option<String>) -> Annotation {
    let mut a = Annotation::text(id, x, y, "un nœud de la carte");
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(220.0), Some(90.0));
    }
    a.set_membrane_id(membrane);
    a
}

/// Les membranes, leurs textes (trois rangées de quatre), puis les flèches : les trois quarts
/// dans leur membrane, le reste vers une voisine.
fn la_carte() -> Vec<Annotation> {
    let mut noeuds = Vec::new();
    for m in 0..COTE * COTE {
        let (mx, my) = ((m % COTE) as f64 * 1500.0, (m / COTE) as f64 * 1200.0);
        let id = format!("m{m}");
        noeuds.push(Annotation::membrane(
            id.clone(),
            mx,
            my,
            MEMBRANE.0,
            MEMBRANE.1,
        ));
        for t in 0..PAR_MEMBRANE {
            let p = (
                mx + 40.0 + (t % 4) as f64 * 290.0,
                my + 60.0 + (t / 4) as f64 * 280.0,
            );
            noeuds.push(texte(format!("t{m}-{t}"), p, Some(id.clone())));
        }
    }
    let mut hasard = Hasard(0x9E37_79B9_7F4A_7C15);
    for f in 0..FLECHES {
        let m = hasard.sous(COTE * COTE);
        let voisine = match hasard.sous(4) {
            0 => (m + 1) % (COTE * COTE),
            _ => m,
        };
        let (a, b) = (hasard.sous(PAR_MEMBRANE), hasard.sous(PAR_MEMBRANE));
        let mut fl = Annotation::arrow(format!("f{f}"), 0.0, 0.0, 1.0, 1.0);
        if let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = &mut fl
        {
            *source_id = Some(format!("t{m}-{a}"));
            *target_id = Some(format!("t{voisine}-{}", (b + 1 + a) % PAR_MEMBRANE));
        }
        noeuds.push(fl);
    }
    noeuds
}

fn application(remplissage: usize) -> GlucoseApp {
    let mut app = GlucoseApp::new();
    if let Some(b) = app.store.active_board_mut() {
        b.annotations.clear();
        let loin = 1.0e7;
        b.annotations.extend((0..remplissage).map(|k| {
            let p = (loin + (k % 3000) as f64 * 300.0, (k / 3000) as f64 * 200.0);
            texte(format!("r{k}"), p, None)
        }));
        // Posés d'un coup, sans le journal : `add_annotation` coûte la taille du tableau.
        b.annotations.extend(la_carte());
    }
    app.store.version += 1;
    app.store.clear_selection();
    app.store.journal.clear();
    app.renderer.itineraires.accorder_la_tranche(Some(TRANCHE));
    app
}

/// La mémoire résidente du processus, en Mo.
fn residente() -> f64 {
    let statm = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    let pages: f64 = (statm.split_whitespace().nth(1)).map_or(0.0, |p| p.parse().unwrap_or(0.0));
    pages * 4096.0 / 1.0e6
}

/// Les tracés que l'écran montrerait, sans rien chercher.
fn montres(app: &GlucoseApp) -> HashMap<String, Vec<Point>> {
    let board = app.store.active_board().expect("un tableau");
    let noeuds = super::NoeudsDuRendu {
        vues: &[],
        board,
        index: Some(&app.renderer.spatial_hash),
        typographie: &app.renderer.typography,
        math: &app.renderer.math,
        contournement: Some(app.renderer.contournement()),
    };
    (app.renderer.itineraires).sans_chercher(|| {
        (board.fleches())
            .filter_map(|f| {
                Some((
                    f.id().to_string(),
                    glucose_core::arrow::path_with(f, noeuds)?,
                ))
            })
            .collect()
    })
}

/// Le rattrapage jusqu'au repos, tranche par tranche : ce qu'il a coûté.
fn rattraper(app: &mut GlucoseApp, quoi: &str) {
    let (memoire, cherchees) = (residente(), app.renderer.itineraires.recherches());
    let mut durees = Vec::new();
    let debut = Instant::now();
    loop {
        let t = Instant::now();
        let suite = app.renderer.rattraper_les_itineraires(&app.store);
        durees.push(t.elapsed().as_secs_f64() * 1e3);
        if suite.is_none() {
            break;
        }
    }
    let total = debut.elapsed().as_secs_f64() * 1e3;
    retard(&durees);
    durees.sort_by(f64::total_cmp);
    let rang = |q: f64| durees[((durees.len() - 1) as f64 * q) as usize];
    println!(
        "{quoi} : {} tranches, médiane {:.2} ms, p99 {:.2} ms, pire {:.2} ms ; le fond entier \
         {total:.0} ms ; {} itinéraires cherchés ; mémoire résidente {:+.1} Mo",
        durees.len(),
        rang(0.5),
        rang(0.99),
        durees[durees.len() - 1],
        app.renderer.itineraires.recherches() - cherchees,
        residente() - memoire
    );
}

/// **Le retard d'un geste** (le doute du chef, 17 h 09) : un événement qui arrive pendant le fond
/// attend la fin de la tranche en cours — le réveil ne lit ses événements qu'entre deux tranches.
/// Dix mille arrivées réparties sur le temps où le rattrapage travaille : médiane et p99.
fn retard(durees: &[f64]) {
    let occupe: f64 = durees.iter().sum();
    let mut attentes: Vec<f64> = (0..10_000)
        .map(|k| {
            let mut t = occupe * (k as f64 + 0.5) / 10_000.0;
            for d in durees {
                if t < *d {
                    return d - t;
                }
                t -= d;
            }
            0.0
        })
        .collect();
    attentes.sort_by(f64::total_cmp);
    println!(
        "  un geste arrivé pendant le fond attend : médiane {:.2} ms, p99 {:.2} ms (sur {occupe:.1} \
         ms de travail)",
        attentes[5_000], attentes[9_900]
    );
}

/// Combien des flèches que l'écran montrait ont glissé quand le fond a été payé, et de combien.
fn glissement(avant: &HashMap<String, Vec<Point>>, apres: &HashMap<String, Vec<Point>>) {
    let (mut n, mut pire) = (0, 0.0_f64);
    for (id, a) in avant {
        let Some(b) = apres.get(id).filter(|b| *b != a) else {
            continue;
        };
        n += 1;
        let e = (a.iter().zip(b)).map(|(p, q)| (p.0 - q.0).hypot(p.1 - q.1));
        pire = pire.max(e.fold(0.0, f64::max));
    }
    println!("  glissement unique : {n} flèches de l'écran, pire {pire:.2} unités");
}

/// Ce que l'écran montre et doit, une image à cette caméra : les seules flèches qu'il voit.
fn une_image(app: &mut GlucoseApp, vue: Viewport) -> HashMap<String, Vec<Point>> {
    let board = app.store.project.active_board_id.clone();
    app.store.set_viewport(&board, vue);
    // L'image cherche tout ce qu'elle montre, sans tranche : ce qui glisse ensuite ne doit qu'au
    // fond, pas aux dettes de l'image.
    app.renderer.itineraires.accorder_la_tranche(None);
    let t = Instant::now();
    app.une_image_sans_fenetre(ECRAN);
    println!(
        "  l'image entière : {:.1} ms",
        t.elapsed().as_secs_f64() * 1e3
    );
    app.renderer.itineraires.accorder_la_tranche(Some(TRANCHE));
    let tableau = glucose_core::arrow::boites_du_tableau(app.store.active_board().expect("tab"));
    let ecran = glucose_core::geometry::Rect::new(0.0, 0.0, 1920.0, 1080.0);
    let mut montres = montres(app);
    montres.retain(|id, _| {
        let fleche = app
            .store
            .active_board()
            .and_then(|b| b.fleches().find(|f| f.id() == id));
        let bouts = fleche.and_then(|f| match f {
            Annotation::Arrow { source_id, .. } => source_id.as_ref(),
            _ => None,
        });
        bouts
            .and_then(|s| tableau.get(s.as_str()))
            .is_some_and(|r| r.overlaps(ecran))
    });
    montres
}

#[test]
#[ignore = "banc du bug 149 : GLUCOSE_BANC_149=1, en --release"]
fn banc_149_le_fond() {
    if std::env::var("GLUCOSE_BANC_149").is_err() {
        return;
    }
    let remplissage = (std::env::var("GLUCOSE_BANC_149_REMPLISSAGE").ok())
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let avant = residente();
    let t = Instant::now();
    let mut app = application(remplissage);
    let n = app.store.active_board().map_or(0, |b| b.annotations.len());
    println!(
        "{n} nœuds ({remplissage} de remplissage), {FLECHES} flèches : bâti en {:.0} ms, {:.0} Mo",
        t.elapsed().as_secs_f64() * 1e3,
        residente() - avant
    );
    let vue = Viewport {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };
    let ecran = une_image(&mut app, vue);
    rattraper(&mut app, "l'ouverture");
    glissement(&ecran, &une_image(&mut app, vue));
    let board = app.store.project.active_board_id.clone();
    app.store.select_annotation("t55-5".into(), false);
    app.store.move_selected(&board, 0.0, 30.0);
    app.store.clear_selection();
    let ecran = une_image(&mut app, vue);
    rattraper(&mut app, "un geste (un nœud déplacé)");
    glissement(&ecran, &une_image(&mut app, vue));
}
