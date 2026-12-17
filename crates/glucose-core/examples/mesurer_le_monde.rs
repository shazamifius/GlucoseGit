//! **La plus grande coordonnée d'un document** (fiche 405, point 2 du chef) : où s'étend le monde
//! qu'on dessine vraiment. À lancer sur une **copie**, jamais sur son dossier :
//! `cargo run --release -p glucose-core --example mesurer_le_monde -- <copie.glucose>…`
//! Rend, par document, les cinq bords les plus loin de l'origine (le nœud, son tableau), et les
//! vues et signets les plus lointains.

use glucose_core::persist::histoire;

fn main() {
    for chemin in std::env::args().skip(1) {
        let mut f = std::fs::File::open(&chemin).expect("la copie s'ouvre");
        let projet = histoire::ouvrir(&mut f).expect("la copie se lit").projet;
        let mut bords: Vec<(f64, String)> = Vec::new();
        let mut vues: Vec<(f64, String)> = Vec::new();
        let mut noeuds = 0usize;
        for b in &projet.boards {
            for a in &b.annotations {
                let r = a.bounds();
                let loin = [r.left, r.top, r.left + r.width, r.top + r.height]
                    .into_iter()
                    .fold(0.0_f64, |m, v| m.max(v.abs()));
                bords.push((loin, format!("{} ({}) {r:?}", a.id(), b.name)));
                noeuds += 1;
            }
            for i in &b.images {
                let r = i.bounds();
                let loin = [r.left, r.top, r.left + r.width, r.top + r.height]
                    .into_iter()
                    .fold(0.0_f64, |m, v| m.max(v.abs()));
                bords.push((loin, format!("image {} ({}) {r:?}", i.id, b.name)));
                noeuds += 1;
            }
            let v = b.viewport;
            let centre = (v.x / v.scale).abs().max((v.y / v.scale).abs());
            vues.push((centre, format!("vue de {} : {v:?}", b.name)));
            for (nom, s) in &b.bookmarks {
                let c = (s.x / s.scale).abs().max((s.y / s.scale).abs());
                vues.push((c, format!("signet {nom} de {} : {s:?}", b.name)));
            }
        }
        bords.sort_by(|a, b| b.0.total_cmp(&a.0));
        vues.sort_by(|a, b| b.0.total_cmp(&a.0));
        println!(
            "== {chemin} : {} tableaux, {noeuds} nœuds et images",
            projet.boards.len()
        );
        for (d, quoi) in bords.iter().take(5) {
            println!("  bord à {d:.0} px : {quoi}");
        }
        for (d, quoi) in vues.iter().take(3) {
            println!("  regard à {d:.0} px : {quoi}");
        }
    }
}
