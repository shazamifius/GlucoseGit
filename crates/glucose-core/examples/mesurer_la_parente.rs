//! **Combien de temps prend la parenté des textes** (🐞 547) : sur le tableau actif d'une copie d'un document, puis sur le même
//! grossi à d'autres tailles, chaque texte de plus fait des mots de deux autres.
//!
//! ```text
//! cargo run --release -p glucose-core --example mesurer_la_parente -- copie.glucose 2000 10000
//! ```

use glucose_core::persist::histoire;
use glucose_core::sens::{self, familles, lettres};
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(copie) = args.next() else {
        return eprintln!("usage : mesurer_la_parente <copie.glucose> [combien de textes…]");
    };
    let f = std::fs::File::open(copie).expect("la copie");
    let ouvert = histoire::ouvrir(&mut std::io::BufReader::new(&f)).expect("un document Glucose");
    let actif = &ouvert.projet.active_board_id;
    let tableau = (ouvert.projet.boards.iter().find(|b| b.id == *actif)).expect("le tableau actif");
    let textes: Vec<String> = sens::textes_du_tableau(tableau)
        .map(|(_, t)| t.to_string())
        .collect();
    mesurer(&textes);
    for n in args.filter_map(|a| a.parse::<usize>().ok()) {
        mesurer(&grossir(&textes, n));
    }
}

/// `n` textes : les vrais, puis des moitiés de deux d'entre eux mises bout à bout.
fn grossir(textes: &[String], n: usize) -> Vec<String> {
    let moitie = |t: &str, fin: bool| {
        let mots: Vec<&str> = t.split_whitespace().collect();
        let milieu = mots.len().div_ceil(2);
        match fin {
            true => mots[milieu..].join(" "),
            false => mots[..milieu].join(" "),
        }
    };
    (0..n)
        .map(|i| match textes.get(i) {
            Some(t) => t.clone(),
            None => {
                let (a, b) = (i * 7919 % textes.len(), i * 104_729 % textes.len());
                moitie(&textes[a], false) + " " + &moitie(&textes[b], true)
            }
        })
        .collect()
}

fn mesurer(textes: &[String]) {
    let modele = sens::embarque().expect("le modèle embarqué");
    let debut = Instant::now();
    let lus: Vec<_> = textes
        .iter()
        .filter_map(|t| Some((modele.plonger(t)?, lettres::comptes(t))))
        .collect();
    let (vecteurs, creux): (Vec<_>, Vec<_>) = lus.into_iter().unzip();
    let lire = debut.elapsed();
    let debut = Instant::now();
    let melange = lettres::ressemblances(&vecteurs, &lettres::peser(&creux));
    let paires = debut.elapsed();
    let debut = Instant::now();
    let parente = familles::parente_selon(&vecteurs, melange, None);
    println!(
        "{} textes : {lire:.2?} à les lire, {paires:.2?} pour les paires, {:.2?} pour {} familles",
        vecteurs.len(),
        debut.elapsed(),
        parente.teintes.len(),
    );
}
