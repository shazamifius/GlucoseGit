//! **Ce que coûte un appel d'IA branchée sur une seule membrane** : le petit document se refait à chaque appel, deux ou
//! trois fois s'il écrit. Chaque membrane du document est essayée ; le fichier s'ouvre en lecture, rien ne s'y écrit.
//!
//! ```text
//! cargo run --profile essai -p glucose-desktop --example bench_enclos -- copie.glucose [fois]
//! ```
//!
//! `fois` : le document grossi d'autant, ses nœuds recopiés plus bas ; les membranes essayées restent les siennes.

use glucose_core::persist::histoire;
use glucose_core::store::enclos::{Acces, Ouvre, ICI};
use glucose_core::store::Store;
use glucose_core::types::Annotation;
use std::time::Instant;

const FOIS: usize = 15;

fn main() {
    let Some(chemin) = std::env::args().nth(1) else {
        return eprintln!("usage : bench_enclos <document.glucose>");
    };
    let f = std::fs::File::open(&chemin).expect("le document");
    let ouvert = histoire::ouvrir(&mut std::io::BufReader::new(&f)).expect("un document Glucose");
    let mut s = Store::new("");
    s.load_project(ouvert.projet);
    let ou: Vec<(String, String)> = (s.toutes_les_membranes())
        .map(|(t, a)| (t.clone(), a.id().to_string()))
        .collect();
    grossir(&mut s, std::env::args().nth(2).and_then(|n| n.parse().ok()));
    let noeuds: usize = (s.project.boards.iter()).map(|b| b.annotations.len()).sum();
    let (mut lire, mut ecrire, mut refus) = (Vec::new(), Vec::new(), Vec::new());
    let mut sans = Vec::new();
    for (tableau, membrane) in &ou {
        let acces = Acces {
            tableau: tableau.clone(),
            reglages: vec![Ouvre {
                ecrites: vec![membrane.clone()],
                lues: Vec::new(),
            }],
            marque: "bq7".into(),
            signature: "Banc".into(),
        };
        lire.push(mediane(|_| {
            let debut = Instant::now();
            std::hint::black_box(s.petit_document(&acces));
            Some(debut.elapsed().as_secs_f64() * 1000.0)
        }));
        ecrire.push(mediane(|n| {
            let debut = Instant::now();
            let mut petit = s.petit_document(&acces)?;
            let texte = Annotation::text(format!("bq7-{n}"), 0.0, 0.0, "un mot");
            let pose =
                (petit.store).geste_d_agent(|p| p.poser_pour_un_agent(ICI, texte, Some(membrane)));
            let fait = pose.and_then(|()| s.rejouer_de_l_enclos(&acces, petit));
            let duree = debut.elapsed().as_secs_f64() * 1000.0;
            // Un refus sort plus tôt : il ne compte pas dans la durée d'une écriture.
            if let Err(pourquoi) = fait {
                refus.push(pourquoi.to_string());
                return None;
            }
            s.undo();
            Some(duree)
        }));
        // Le même geste d'une IA qui a tout le document : ce que l'accès ajoute est la différence.
        sans.push(mediane(|n| {
            let texte = Annotation::text(format!("bq7-{n}"), 0.0, 0.0, "un mot");
            let debut = Instant::now();
            let pose = s.geste_d_agent(|p| p.poser_pour_un_agent(tableau, texte, Some(membrane)));
            let duree = debut.elapsed().as_secs_f64() * 1000.0;
            pose.ok()?;
            s.undo();
            Some(duree)
        }));
    }
    println!(
        "{noeuds} nœuds, {} membranes, {} écritures refusées, dont : {:?}",
        ou.len(),
        refus.len(),
        refus.first()
    );
    dire("lire  (petit document)", lire);
    dire("écrire (et le juge)", ecrire);
    dire("écrire sans accès    ", sans);
}

/// Recopie chaque nœud `fois` − 1 fois, sous un autre nom et loin du premier.
fn grossir(s: &mut Store, fois: Option<usize>) {
    let mut projet = s.project.clone();
    for b in &mut projet.boards {
        let siens = b.annotations.clone();
        for n in 1..fois.unwrap_or(1) {
            for a in &siens {
                let mut copie = a.clone();
                copie.set_id(format!("{}-copie-{n}", a.id()));
                copie.set_membrane_id(a.membrane_id().map(|m| format!("{m}-copie-{n}")));
                copie.translate(0.0, 200_000.0 * n as f64);
                b.annotations.push(copie);
            }
        }
    }
    s.load_project(projet);
}

/// La médiane de ces essais, en millisecondes.
fn mediane(mut essai: impl FnMut(usize) -> Option<f64>) -> f64 {
    let mut t: Vec<f64> = (0..FOIS).filter_map(&mut essai).collect();
    t.sort_by(f64::total_cmp);
    t.get(t.len() / 2).copied().unwrap_or(f64::NAN)
}

fn dire(quoi: &str, mut t: Vec<f64>) {
    t.retain(|ms| !ms.is_nan());
    t.sort_by(f64::total_cmp);
    let a = |part: usize| t[(t.len() - 1) * part / 100];
    println!(
        "{quoi} : médiane {:.2} ms, 95 % sous {:.2} ms, pire {:.2} ms",
        a(50),
        a(95),
        a(100)
    );
}
