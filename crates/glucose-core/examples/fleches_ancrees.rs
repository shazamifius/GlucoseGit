//! **Les phrases que les flèches d'un document désignent** (fiche 497), lues dans une copie, sans y écrire : une ligne
//! par flèche qui en porte, aujourd'hui ou à un moment de son histoire (la dernière fois qu'elle en a porté) — le tableau, la flèche, sa source, sa cible, la phrase de départ, la phrase d'arrivée —,
//! séparées par une tabulation. Un bout sans phrase est vide ; plusieurs phrases, séparées par « ¶ ».
//!
//! ```text
//! cargo run -p glucose-core --example fleches_ancrees -- <copie.glucose>
//! ```

use glucose_core::persist::histoire;
use glucose_core::store::journal::Edit;
use glucose_core::types::{Annotation, TextSelection};
use std::collections::BTreeMap;
use std::io::{BufReader, Read, Seek, SeekFrom};

fn phrases(choisies: Option<&TextSelection>) -> String {
    let dites = match choisies {
        None => Vec::new(),
        Some(TextSelection::Legacy(phrase)) => vec![phrase.as_str()],
        Some(TextSelection::Anchors(ancres)) => ancres.iter().map(|a| a.quote.as_str()).collect(),
    };
    let sans_blancs = |p: &str| p.split_whitespace().collect::<Vec<_>>().join(" ");
    let nettes: Vec<String> = dites.into_iter().map(sans_blancs).collect();
    nettes.join(" ¶ ")
}

/// Ce que dit cette flèche, si elle désigne au moins une phrase.
fn ligne(tableau: &str, a: &Annotation) -> Option<(String, String)> {
    let Annotation::Arrow {
        id,
        source_id,
        target_id,
        source_text_sel,
        target_text_sel,
        ..
    } = a
    else {
        return None;
    };
    let bouts = [source_text_sel, target_text_sel].map(|s| phrases(s.as_ref()));
    let nom = |i: &Option<String>| i.clone().unwrap_or_default();
    let (source, cible) = (nom(source_id), nom(target_id));
    let champs = [tableau, id, &source, &cible, &bouts[0], &bouts[1]].join("\t");
    bouts
        .iter()
        .any(|b| !b.is_empty())
        .then(|| (id.clone(), champs))
}

fn main() {
    let chemin = std::env::args().nth(1).expect("un document");
    let mut fichier = std::fs::File::open(&chemin).expect("le document s'ouvre");
    let ouvert = histoire::ouvrir(&mut BufReader::new(&fichier)).expect("il se lit");
    let mut dites = BTreeMap::new();
    let (mut lus, mut illisibles) = (0, 0);
    for repere in &ouvert.gestes {
        let mut octets = vec![0; repere.tranche.longueur as usize];
        fichier
            .seek(SeekFrom::Start(repere.tranche.offset))
            .expect("se place");
        fichier.read_exact(&mut octets).expect("se lit");
        let Ok(geste) = histoire::lire_geste(&octets) else {
            illisibles += 1;
            continue;
        };
        lus += 1;
        for edit in &geste.transaction.edits {
            if let Edit::Annotation { board, slot } = edit {
                dites.extend(slot.after.iter().filter_map(|a| ligne(board, a)));
            }
        }
    }
    let toutes = |t: &glucose_core::types::Board| t.annotations.len();
    let presentes = ouvert.projet.boards.iter();
    dites.extend(
        presentes
            .clone()
            .flat_map(|t| t.annotations.iter().filter_map(|a| ligne(&t.id, a))),
    );
    for champs in dites.values() {
        println!("{champs}");
    }
    let nœuds: usize = presentes.map(toutes).sum();
    eprintln!("{nœuds} annotation(s) aujourd'hui ; {lus} geste(s) lus, {illisibles} illisible(s)");
}
