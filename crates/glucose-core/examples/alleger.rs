//! **Alléger une copie d'un document, et le mesurer** (fiche 331) : la récriture, sa
//! comparaison, les tailles, et le saut le plus lent de la Time Machine avant et après.
//!
//! ```text
//! cargo run --release -p glucose-core --example alleger -- <copie.glucose> <sortie.glucose>
//! cargo run --release -p glucose-core --example alleger -- --comparer <ancien> <neuf>
//! ```
//!
//! Jamais sur son fichier : sur une copie.

use glucose_core::persist::histoire::{self, Ouvert};
use std::fs::File;
use std::io::BufReader;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [mode, ancien, neuf] = &args[..] {
        // `--comparer` : ce que Glucose a allégé, contre l'original qu'il a rangé.
        assert_eq!(
            mode, "--comparer",
            "usage : alleger --comparer <ancien> <neuf>"
        );
        histoire::comparer(
            &mut BufReader::new(File::open(ancien).unwrap()),
            &mut BufReader::new(File::open(neuf).unwrap()),
        )
        .expect("la même chose");
        println!("identiques");
        return mesurer("neuf", neuf);
    }
    let [source, sortie] = &args[..] else {
        eprintln!("usage : alleger <copie.glucose> <sortie.glucose> | --comparer <ancien> <neuf>");
        std::process::exit(2);
    };
    let t = Instant::now();
    let mut lu = BufReader::new(File::open(source).expect("la copie"));
    let mut ecrit = File::create(sortie).expect("la sortie");
    let rapport = histoire::recrire(&mut lu, &mut ecrit).expect("récrit");
    ecrit.sync_all().expect("sur le disque");
    println!("récrit en {:.2} s : {rapport:?}", t.elapsed().as_secs_f64());
    let t = Instant::now();
    histoire::comparer(
        &mut BufReader::new(File::open(source).unwrap()),
        &mut BufReader::new(File::open(sortie).unwrap()),
    )
    .expect("la même chose");
    println!("comparé en {:.2} s : identiques", t.elapsed().as_secs_f64());
    for (nom, chemin) in [("avant", source), ("après", sortie)] {
        mesurer(nom, chemin);
    }
}

/// Le poids des gestes et des instantanés, puis chaque saut qui rejoue le plus : juste avant
/// chaque instantané, et le dernier geste.
fn mesurer(nom: &str, chemin: &str) {
    let mut r = BufReader::new(File::open(chemin).unwrap());
    let t = Instant::now();
    let o = histoire::ouvrir(&mut r).unwrap();
    let ouvrir = t.elapsed().as_secs_f64();
    let gestes: u64 = o.gestes.iter().map(|g| g.tranche.longueur).sum();
    let inst: u64 = o.instantanes.iter().map(|i| i.tranche.longueur).sum();
    let mut sauts = Vec::new();
    for k in points(&o) {
        let t = Instant::now();
        histoire::etat_au_geste(&mut r, &o, k).unwrap();
        sauts.push((t.elapsed().as_secs_f64() * 1000.0, k));
    }
    sauts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let median = sauts[sauts.len() / 2].0;
    let (pire, k) = sauts[sauts.len() - 1];
    println!(
        "{nom} : {:.1} Mo, gestes {:.1} Mo ({}), instantanés {:.1} Mo ({}), ouvert en {:.0} ms ; \
         saut le plus lent {pire:.0} ms (au geste {k}), médian {median:.0} ms",
        std::fs::metadata(chemin).unwrap().len() as f64 / 1e6,
        gestes as f64 / 1e6,
        o.gestes.len(),
        inst as f64 / 1e6,
        o.instantanes.len(),
        ouvrir * 1000.0,
    );
}

fn points(o: &Ouvert) -> Vec<usize> {
    let mut p: Vec<usize> = (o.instantanes.iter())
        .map(|i| i.apres.saturating_sub(1))
        .chain([o.gestes.len()])
        .collect();
    p.dedup();
    p
}
