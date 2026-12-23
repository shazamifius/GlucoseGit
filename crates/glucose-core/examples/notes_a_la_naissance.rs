//! **Où naît une note, et où elle finit** (fiche 501) : lu dans une copie, sans y écrire. Une ligne par note ou post-it
//! que l'humain a posé, séparée par des tabulations :
//!
//! la note · sa membrane une minute après · sa dernière membrane, aujourd'hui ou avant de partir · celle de son plus proche voisin · celles des nœuds
//! à qui l'humain l'a reliée dans la minute, séparées par une virgule · la distance au voisin, en hauteurs de note · sa membrane d'aujourd'hui
//! existait-elle déjà · « la », « partie », ou « breve » (retirée dans la minute)
//!
//! Un champ vide : aucune. Tout se lit dans l'état de la minute, jamais dans celui de la fin, sauf la réponse.
//!
//! ```text
//! cargo run --release -p glucose-core --example notes_a_la_naissance -- <copie.glucose> <membrane à exclure>…
//! ```

use glucose_core::geometry::Rect;
use glucose_core::persist::histoire;
use glucose_core::store::journal::Edit;
use glucose_core::types::{Annotation, Board};
use std::collections::{HashMap, HashSet};
use std::io::{BufReader, Read, Seek, SeekFrom};

/// Ce qu'on appelle « à sa naissance » : ce que la main fait dans la minute.
const MINUTE: i64 = 60_000;

fn est_une_note(a: &Annotation) -> bool {
    matches!(a, Annotation::Text { .. } | Annotation::Sticky { .. })
}

/// Les nœuds d'un tableau : leur boîte et leur membrane.
fn noeuds(t: &Board) -> HashMap<&str, (Rect, Option<&str>)> {
    let notes = t.annotations.iter().filter_map(|a| {
        let boite = a.rect()?;
        Some((a.id(), (boite, a.membrane_id())))
    });
    let images = t.images.iter();
    let images = images.map(|i| (i.id.as_str(), (i.rect(), i.membrane_id.as_deref())));
    notes.chain(images).collect()
}

/// L'écart entre deux boîtes ; nul quand elles se touchent.
fn ecart(a: &Rect, b: &Rect) -> f64 {
    let dx = (b.left - (a.left + a.width))
        .max(a.left - (b.left + b.width))
        .max(0.0);
    let dy = (b.top - (a.top + a.height))
        .max(a.top - (b.top + b.height))
        .max(0.0);
    dx.hypot(dy)
}

/// La ligne de cette note, lue dans l'état de sa minute.
fn ligne(id: &str, avant: &Board, aujourd_hui: Option<&str>) -> Option<String> {
    let la = noeuds(avant);
    let (boite, membrane) = *la.get(id)?;
    let est_membrane: HashSet<&str> = (avant.annotations.iter())
        .filter(|a| matches!(a, Annotation::Membrane { .. }))
        .map(Annotation::id)
        .collect();
    let voisin = la
        .iter()
        .filter(|(autre, _)| **autre != id && !est_membrane.contains(**autre))
        .map(|(_, (b, m))| (ecart(&boite, b), *m))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let mut relies = Vec::new();
    for a in &avant.annotations {
        let Annotation::Arrow {
            source_id,
            target_id,
            ..
        } = a
        else {
            continue;
        };
        let bout = match (source_id.as_deref(), target_id.as_deref()) {
            (Some(s), Some(c)) if s == id => c,
            (Some(s), Some(c)) if c == id => s,
            _ => continue,
        };
        // Reliée à une membrane, c'est d'elle qu'on parle ; à un nœud, de la sienne.
        let vers = if est_membrane.contains(bout) {
            Some(bout)
        } else {
            la.get(bout).and_then(|n| n.1)
        };
        relies.push(vers.unwrap_or("-").to_string());
    }
    let (loin, a_cote) = voisin.unwrap_or((f64::INFINITY, None));
    let dit = |m: Option<&str>| m.unwrap_or_default().to_string();
    Some(
        [
            id.to_string(),
            dit(membrane),
            dit(aujourd_hui),
            dit(a_cote),
            relies.join(","),
            format!("{:.2}", loin / boite.height.max(1.0)),
            aujourd_hui
                .is_none_or(|m| est_membrane.contains(m))
                .to_string(),
        ]
        .join("\t"),
    )
}

/// Une note que l'humain a posée : quand, et sur quel tableau.
struct Nee {
    rang: usize,
    tableau: String,
}

/// **Tout ce que l'histoire dit des membranes**, relu geste après geste.
#[derive(Default)]
struct Relecture {
    nees: HashMap<String, Nee>,
    /// La dernière membrane connue de chaque nœud, disparus compris.
    mere: HashMap<String, Option<String>>,
}

impl Relecture {
    fn lire(&mut self, rang: usize, humain: bool, edits: &[Edit]) {
        for edit in edits {
            let Edit::Annotation { board, slot } = edit else {
                continue;
            };
            // Partie, sa dernière membrane reste ce qu'elle était.
            let Some(a) = &slot.after else {
                continue;
            };
            let id = a.id().to_string();
            let membrane = a.membrane_id().map(str::to_string);
            self.mere.insert(id.clone(), membrane);
            if slot.before.is_none() && humain && est_une_note(a) {
                let tableau = board.clone();
                self.nees.entry(id).or_insert(Nee { rang, tableau });
            }
        }
    }

    /// Ce nœud vit-il, ou a-t-il fini, dans une membrane exclue ?
    fn exclue(&self, id: &str, exclues: &HashSet<String>) -> bool {
        let mut vus = HashSet::new();
        let mut ici = self.mere.get(id).cloned().flatten();
        while let Some(m) = ici.filter(|m| vus.insert(m.clone())) {
            if exclues.contains(&m) {
                return true;
            }
            ici = self.mere.get(&m).cloned().flatten();
        }
        false
    }
}

fn main() {
    let mut mots = std::env::args().skip(1);
    let chemin = mots.next().expect("un document");
    let exclues: HashSet<String> = mots.collect();
    let mut lecteur = BufReader::new(std::fs::File::open(&chemin).expect("le document s'ouvre"));
    let ouvert = histoire::ouvrir(&mut lecteur).expect("il se lit");
    let mut relu = Relecture::default();
    for (rang, repere) in ouvert.gestes.iter().enumerate() {
        let agent = (ouvert.auteurs.get(&repere.auteur)).is_some_and(|a| a.agent);
        let mut octets = vec![0; repere.tranche.longueur as usize];
        lecteur
            .seek(SeekFrom::Start(repere.tranche.offset))
            .expect("se place");
        lecteur.read_exact(&mut octets).expect("se lit");
        if let Ok(geste) = histoire::lire_geste(&octets) {
            relu.lire(rang, !agent, &geste.transaction.edits);
        }
    }
    // Encore là : présente dans le document d'aujourd'hui, sur n'importe quel tableau.
    let presentes: HashSet<&str> = (ouvert.projet.boards.iter())
        .flat_map(|t| t.annotations.iter().map(Annotation::id))
        .collect();
    let (mut dites, mut hors, mut perdues) = (0, 0, 0);
    let mut dans_l_ordre: Vec<_> = relu.nees.iter().collect();
    dans_l_ordre.sort_by_key(|(_, n)| n.rang);
    for (id, nee) in dans_l_ordre {
        if relu.exclue(id, &exclues) {
            hors += 1;
            continue;
        }
        let limite = ouvert.gestes[nee.rang].instant + MINUTE;
        let suite = ouvert.gestes[nee.rang..].iter();
        let combien = suite.take_while(|g| g.instant <= limite).count().max(1);
        let finale = relu.mere.get(id).and_then(|m| m.as_deref());
        // Retirée dans la minute même : l'état d'après sa naissance dit encore où elle est née.
        let dite = [combien, 1].into_iter().find_map(|c| {
            let etat = histoire::etat_au_geste(&mut lecteur, &ouvert, nee.rang + c).ok()?;
            let la = etat.boards.iter().find(|t| t.id == nee.tableau)?;
            let vie = if c < combien {
                "breve"
            } else if presentes.contains(id.as_str()) {
                "la"
            } else {
                "partie"
            };
            Some(format!("{}\t{vie}", ligne(id, la, finale)?))
        });
        match dite {
            Some(l) => {
                dites += 1;
                println!("{l}");
            }
            None => perdues += 1,
        }
    }
    eprintln!("{dites} note(s) dites, {hors} exclue(s), {perdues} sans état relisible");
}
