//! **Où passe le temps d'une écriture d'IA** sur un grand tableau (🐞 340) : chaque étape à part,
//! la médiane de quarante poses, sur le quadrillage d'essai.
//!
//! ```text
//! cargo run --profile essai -p glucose-core --example mesurer_une_ecriture -- [nœuds] [reel]
//! ```
//!
//! `reel` : chaque texte a une hauteur montrée, et une membrane sur dix est minimisée, comme dans un vrai document.

use glucose_core::geometry::Rect;
use glucose_core::store::agents::Maison;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, MembraneMode};
use std::time::Instant;

const POSES: usize = 40;

/// Un tableau de textes, par paquets de cent dans des membranes.
fn tableau(n: usize) -> (Store, String) {
    let mut s = Store::new("mesure");
    let b = s.project.active_board_id.clone();
    let board = s.active_board_mut().expect("un tableau");
    board.annotations.clear();
    for i in 0..n {
        let (paquet, rang) = (i / 100, i % 100);
        let coin = ((paquet % 10) as f64 * 3000.0, (paquet / 10) as f64 * 2000.0);
        let nom = format!("m{paquet}");
        if rang == 0 {
            let m = Annotation::membrane(&nom, coin.0, coin.1, 2800.0, 1800.0);
            board.annotations.push(m);
        }
        let (x, y) = ((rang % 10) as f64 * 270.0, (rang / 10) as f64 * 170.0);
        let mut t = Annotation::text(
            format!("t{i}"),
            coin.0 + 40.0 + x,
            coin.1 + 60.0 + y,
            "un texte",
        );
        if let Annotation::Text { width, height, .. } = &mut t {
            (*width, *height) = (Some(240.0), Some(60.0));
        }
        t.set_membrane_id(Some(nom));
        board.annotations.push(t);
    }
    (s, b)
}

fn comme_un_vrai(s: &mut Store) {
    let board = s.active_board_mut().expect("un tableau");
    let mut montrees = Vec::new();
    for (i, a) in board.annotations.iter_mut().enumerate() {
        match a {
            Annotation::Membrane { mode, .. } if i % 1010 == 0 => *mode = MembraneMode::Minimized,
            Annotation::Text { id, .. } => montrees.push((id.clone(), 60.0)),
            _ => {}
        }
    }
    s.hauteurs_montrees.extend(montrees);
}

fn mediane(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    let n = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(10_000);
    let (mut s, b) = tableau(n);
    if std::env::args().nth(2).as_deref() == Some("reel") {
        comme_un_vrai(&mut s);
    }
    let mut temps: Vec<(&str, Vec<f64>)> = Vec::new();
    let mut noter = |nom: &'static str, debut: Instant| {
        let ms = debut.elapsed().as_secs_f64() * 1000.0;
        match temps.iter_mut().find(|(k, _)| *k == nom) {
            Some((_, v)) => v.push(ms),
            None => temps.push((nom, vec![ms])),
        }
    };
    for i in 0..POSES {
        let id = format!("ia-{i}");
        let voulue = Rect::new(-5000.0, i as f64 * 200.0, 300.0, 80.0);
        let t = Instant::now();
        let place = s
            .place_libre(&b, voulue, Maison::OuIlTombe, &[&id])
            .expect("une place");
        noter("place_libre, la place est libre", t);
        let prise = Rect::new(9_100.0 + i as f64 * 30.0, 4_240.0, 300.0, 80.0);
        let t = Instant::now();
        let ailleurs = s.place_libre(&b, prise, Maison::OuIlTombe, &[&id]);
        noter("place_libre, elle est prise", t);
        std::hint::black_box(ailleurs.expect("une autre place"));
        let t = Instant::now();
        std::hint::black_box(s.decrire_pour_un_agent(&b).expect("décrit"));
        noter("(pour mémoire) décrire tout le tableau", t);
        let mut a = Annotation::text(&id, place.x, place.y, "écrit par une IA");
        if let Annotation::Text { width, height, .. } = &mut a {
            (*width, *height) = (Some(300.0), Some(80.0));
        }
        let t = Instant::now();
        s.geste_d_agent(|s| s.poser_pour_un_agent(&b, a, None))
            .expect("posé");
        noter("poser (geste entier)", t);
        let t = Instant::now();
        s.ecrire_le_texte(&b, &id, "récrit par une IA");
        noter("récrire un texte", t);
    }
    println!("{n} nœuds, médiane de {POSES}, en ms :");
    for (nom, v) in temps {
        println!("  {:8.3}  {nom}", mediane(v));
    }
}
