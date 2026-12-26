//! **Combien coûte un lâcher** quand des nœuds reviennent à leur place, sur 10 000 nœuds : le geste qui ne rend rien, celui qui
//! rend tout, et la relecture du passé. `cargo run --profile essai -p glucose-core --example mesurer_le_retour`

use glucose_core::geometry::Rect;
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use std::time::Instant;

const NOEUDS: usize = 10_000;
const COLONNES: usize = 100;

fn texte(id: String, r: Rect) -> Annotation {
    let mut t = Annotation::text(id, r.left, r.top, "un mot");
    if let Annotation::Text { width, height, .. } = &mut t {
        (*width, *height) = (Some(r.width), Some(r.height));
    }
    t
}

/// Un texte large en haut, et sous lui une grille serrée : l'écrire pousse les `COLONNES` colonnes.
fn tableau() -> (Store, String) {
    let mut s = Store::new("mesure");
    let b = s.project.active_board_id.clone();
    let grille = (0..NOEUDS).map(|i| {
        let (x, y) = (
            (i % COLONNES) as f64 * 220.0,
            100.0 + (i / COLONNES) as f64 * 70.0,
        );
        texte(format!("n{i}"), Rect::new(x, y, 200.0, 50.0))
    });
    let haut = texte(
        "t".into(),
        Rect::new(0.0, 0.0, COLONNES as f64 * 220.0, 50.0),
    );
    let seul = texte("seul".into(), Rect::new(0.0, -5000.0, 200.0, 50.0));
    let ici = s
        .project
        .boards
        .iter_mut()
        .find(|t| t.id == b)
        .expect("le tableau");
    ici.annotations = [haut, seul].into_iter().chain(grille).collect();
    (s, b)
}

fn ecrire(s: &mut Store, b: &str, hauteur: f64) {
    let ici = |s: &Store| {
        s.project
            .annotation(b, "t")
            .and_then(Annotation::rect)
            .expect("t")
    };
    let mut origines = vec![("t".to_string(), ici(s))];
    s.begin_live_edit();
    let r = Rect {
        height: hauteur,
        ..ici(s)
    };
    s.set_annotation_rect(b, "t", r);
    s.pousser_en_ecrivant(b, &mut origines, "t");
    s.end_live_edit();
}

/// Le temps du lâcher seul : ce que la main attend.
fn lacher(s: &mut Store, b: &str, id: &str) -> f64 {
    s.select_annotation(id.to_string(), false);
    s.begin_live_edit();
    s.glisser_la_selection(b, (0.0, -3000.0));
    let debut = Instant::now();
    s.end_live_edit();
    debut.elapsed().as_secs_f64() * 1000.0
}

fn mediane(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

fn main() {
    for (nom, ecrit, qui) in [
        ("rien n'a été poussé", false, "seul"),
        ("un autre nœud s'en va", true, "seul"),
        ("le texte s'en va, 10 000 reviennent", true, "t"),
    ] {
        let temps = (0..7).map(|_| {
            let (mut s, b) = tableau();
            if ecrit {
                ecrire(&mut s, &b, 400.0);
            }
            lacher(&mut s, &b, qui)
        });
        println!("{nom} : {:.2} ms", mediane(temps.collect()));
    }
}
