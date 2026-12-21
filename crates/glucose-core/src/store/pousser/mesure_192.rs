//! **La mesure du 192 A** (fiche 438 § 2, la condition (d) du chef du 21/12 à 18 h 55) : ce que coûte
//! la loi entière pour un texte dont le contenu dépasse, et la seule géométrie contre les murs.
//! `cargo test --release -p glucose-core --lib -- --ignored --nocapture mesure_192`.
use super::mur::s_ecarter_du_mur;
use super::*;
use crate::types::BoardImage;

fn texte(id: &str, x: f64, y: f64) -> Annotation {
    let mut a = Annotation::text(id, x, y, id);
    if let Annotation::Text { width, height, .. } = &mut a {
        (*width, *height) = (Some(150.0), Some(50.0));
    }
    a
}

fn mesurer(cote: usize, murs: bool) {
    let mut s = Store::new("mesure");
    let b = s.project.active_board_id.clone();
    for i in 0..cote {
        for j in 0..cote {
            s.add_annotation(
                &b,
                texte(&format!("t{i}-{j}"), i as f64 * 200.0, j as f64 * 100.0),
            );
        }
    }
    if murs {
        for i in 0..cote / 4 {
            let mut p = BoardImage::new(
                format!("m{i}"),
                i as f64 * 800.0 + 75.0,
                4975.0,
                150.0,
                50.0,
            );
            p.locked = true;
            s.add_image(&b, p);
        }
    }
    let board = s.active_board().unwrap().clone();
    let depart = a_l_origine(&board, &[]);
    let mut t = Vec::new();
    for k in 0..200 {
        let (i, j) = ((k * 7) % cote, (k * 13) % cote);
        let id = format!("t{i}-{j}");
        let r = Rect::new(i as f64 * 200.0, j as f64 * 100.0, 150.0, 200.0);
        let h = |l: f64| 30_000.0 / l;
        let d = std::time::Instant::now();
        let _ = std::hint::black_box(s_ecarter_du_mur(&depart, &id, r, &h));
        t.push(d.elapsed().as_secs_f64() * 1e3);
    }
    t.sort_by(f64::total_cmp);
    eprintln!(
        "{} nœuds, murs {murs} : médiane {:.3} ms, p99 {:.3} ms, max {:.3} ms",
        cote * cote,
        t[t.len() / 2],
        t[t.len() * 99 / 100],
        t[t.len() - 1]
    );
}

#[test]
#[ignore]
fn mesure_192() {
    for cote in [30, 70, 100] {
        mesurer(cote, false);
        mesurer(cote, true);
    }
}

#[test]
#[ignore]
fn mesure_192_geometrie() {
    // 10 000 textes qui dépassent tous, 25 murs : le premier mur sous chacun.
    let murs: Vec<Rect> = (0..25)
        .map(|i| Rect::new(i as f64 * 800.0, 4975.0, 150.0, 50.0))
        .collect();
    let textes: Vec<Rect> = (0..10_000)
        .map(|k| {
            Rect::new(
                (k % 100) as f64 * 200.0,
                (k / 100) as f64 * 100.0,
                150.0,
                300.0,
            )
        })
        .collect();
    let mut t = Vec::new();
    for _ in 0..50 {
        let d = std::time::Instant::now();
        let mut n = 0;
        for r in &textes {
            let bas = (murs.iter())
                .filter(|m| m.left < r.right() && r.left < m.right() && m.top >= r.top)
                .map(|m| m.top)
                .fold(f64::INFINITY, f64::min);
            n += usize::from(bas < r.bottom());
        }
        std::hint::black_box(n);
        t.push(d.elapsed().as_secs_f64() * 1e3);
    }
    t.sort_by(f64::total_cmp);
    eprintln!(
        "géométrie, 10 000 textes × 25 murs : médiane {:.3} ms, p99 {:.3} ms",
        t[25], t[49]
    );
}
