//! **Ce que pèsent les anciens textes d'un document** (fiche 485) : chaque geste garde l'avant entier de ce qu'il change
//! (fiche 325 : l'après seul se dit en différence). Un long texte changé d'une lettre s'écrit donc encore en entier.
//!
//! ```text
//! cargo run --profile essai -p glucose-desktop --example poids_des_textes <copie.glucose> [dossier]
//! ```
//!
//! Lit sans écrire. Avec un dossier, il y pose les gestes et les anciens textes, mis bout à bout, pour les compresser à part.

use glucose_core::persist::histoire;
use glucose_core::store::journal::Edit;
use glucose_core::types::Annotation;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};

/// Une part de l'histoire : combien de fois, combien d'octets.
#[derive(Default, Clone, Copy)]
struct Part(u64, u64);

impl Part {
    fn ajouter(&mut self, octets: usize) {
        *self = Part(self.0 + 1, self.1 + octets as u64);
    }
}

#[derive(Default)]
struct Compte {
    /// L'avant d'un texte dont les mots ont changé, et celui d'un texte seulement retouché (sa taille, sa couleur…).
    changes: Part,
    retouches: Part,
    par_noeud: HashMap<String, Part>,
    par_taille: [Part; 4],
    anciens: Vec<u8>,
}

/// Les tranches de taille d'un texte, en octets.
const TAILLES: [(usize, &str); 4] = [
    (1_000, "moins de 1 000"),
    (5_000, "de 1 000 à 5 000"),
    (20_000, "de 5 000 à 20 000"),
    (usize::MAX, "plus de 20 000"),
];

fn mots(a: &Annotation) -> Option<&str> {
    match a {
        Annotation::Text { text, .. } | Annotation::Sticky { text, .. } => Some(text),
        _ => None,
    }
}

impl Compte {
    fn compter(&mut self, edit: &Edit) {
        let Edit::Annotation { slot, .. } = edit else {
            return;
        };
        let (Some(avant), Some(apres)) = (&slot.before, &slot.after) else {
            return;
        };
        let (Some(a), Some(b)) = (mots(avant), mots(apres)) else {
            return;
        };
        self.anciens.extend_from_slice(a.as_bytes());
        if a == b {
            return self.retouches.ajouter(a.len());
        }
        self.changes.ajouter(a.len());
        let rang = TAILLES.iter().position(|t| a.len() < t.0).unwrap_or(3);
        self.par_taille[rang].ajouter(a.len());
        let noeud = self.par_noeud.entry(avant.id().to_string());
        noeud.or_default().ajouter(a.len());
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(chemin) = args.next() else {
        return eprintln!("usage : poids_des_textes <copie.glucose> [dossier]");
    };
    let mut f = std::fs::File::open(&chemin).expect("la copie");
    let ouvert = histoire::ouvrir(&mut std::io::BufReader::new(&f)).expect("un document");
    let (mut compte, mut gestes) = (Compte::default(), Vec::new());
    for repere in &ouvert.gestes {
        let mut octets = vec![0u8; repere.tranche.longueur as usize];
        f.seek(SeekFrom::Start(repere.tranche.offset))
            .and_then(|_| f.read_exact(&mut octets))
            .expect("un geste");
        let geste = histoire::lire_geste(&octets).expect("un geste lisible");
        geste
            .transaction
            .edits
            .iter()
            .for_each(|e| compte.compter(e));
        gestes.extend(octets);
    }
    let taille = f.metadata().map_or(0, |m| m.len());
    let instantanes: u64 = ouvert.instantanes.iter().map(|i| i.tranche.longueur).sum();
    println!(
        "document {taille} octets ; instantanés {instantanes} ; {} gestes, {} octets",
        ouvert.gestes.len(),
        gestes.len()
    );
    println!(
        "avant d'un texte aux mots changés : {} fois, {} octets",
        compte.changes.0, compte.changes.1
    );
    println!(
        "avant d'un texte retouché         : {} fois, {} octets",
        compte.retouches.0, compte.retouches.1
    );
    for ((_, dit), p) in TAILLES.iter().zip(compte.par_taille) {
        println!(
            "   mots changés, texte {dit:20} : {} fois, {} octets",
            p.0, p.1
        );
    }
    let mut noeuds: Vec<_> = compte.par_noeud.into_iter().collect();
    noeuds.sort_by_key(|(_, p)| std::cmp::Reverse(p.1));
    for (id, p) in noeuds.iter().take(8) {
        println!("   {id:28} {} fois, {} octets", p.0, p.1);
    }
    if let Some(dossier) = args.next() {
        let dossier = std::path::Path::new(&dossier);
        std::fs::write(dossier.join("gestes.bin"), gestes).expect("les gestes");
        std::fs::write(dossier.join("anciens.txt"), compte.anciens).expect("les anciens textes");
    }
}
