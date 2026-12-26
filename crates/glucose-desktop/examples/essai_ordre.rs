//! **« Ranger » sur un vrai document** (ORDRE-2, fiche 587) : chaque tableau en entier, puis chacune de ses membranes, toujours
//! depuis le document d'origine. Jugé par ce qu'il ajoute à `verifier_le_tableau`, et par un second appui, qui ne bouge rien.
//!
//! ```text
//! cargo run -p glucose-desktop --example essai_ordre <copie.glucose> [ecrire=<sortie.glucose>] [avant=<sortie.glucose>] [sans=<id,id>]
//! cargo run -p glucose-desktop --example essai_ordre hasard=<nombre de notes au même niveau>
//! ```
//! `sans` retire d'abord ces nœuds, avec tout ce qu'ils contiennent ; `avant` écrit le document tel qu'il était, sans eux.

use glucose_core::hasard::Hasard;
use glucose_core::persist::histoire;
use glucose_core::store::journal::Provenances;
use glucose_core::store::mettre_en_ordre::calculer;
use glucose_core::store::Store;
use glucose_core::types::{Annotation, AssetStore, Board, Project};
use std::collections::{BTreeSet, HashSet};
use std::time::Instant;

fn store(projet: &Project, provenances: &Provenances) -> Store {
    let mut s = Store::new("essai");
    s.project = projet.clone();
    s.journal.provenances = provenances.clone();
    s
}

/// Ce que la vérification reproche au tableau.
fn reproches(s: &Store, board: &str) -> (BTreeSet<String>, usize) {
    let c = s.verifier_le_tableau(board).expect("un tableau");
    let dits = c.chevauchements.iter().map(|x| format!("couvre {x:?}"));
    let sortis = c.appartenances.iter().map(|x| format!("sorti {x:?}"));
    (dits.chain(sortis).collect(), c.chevauchements.len())
}

fn textes(p: &Project) -> Vec<(String, String, Option<f64>, Option<String>)> {
    (p.boards.iter().flat_map(|b| &b.annotations))
        .filter_map(|a| match a {
            Annotation::Text {
                id,
                text,
                width,
                membrane_id,
                ..
            } => Some((id.clone(), text.clone(), *width, membrane_id.clone())),
            _ => None,
        })
        .collect()
}

/// Range ce tableau, ou cette membrane ; rend ce qu'il en est, en une ligne, et le document rangé.
fn essayer(
    projet: &Project,
    qui: &Provenances,
    board: &str,
    dans: &[String],
) -> Option<(String, Store)> {
    let mut s = store(projet, qui);
    let (avant, _) = reproches(&s, board);
    let t = Instant::now();
    let savoir = s.savoir_ranger(board);
    let su = t.elapsed();
    let t = Instant::now();
    let ordre = calculer(s.board(board)?, &savoir, dans)?;
    let calcul = t.elapsed();
    let t = Instant::now();
    assert!(s.appliquer_l_ordre(board, &ordre), "{board} : refusé");
    let pose = t.elapsed();
    assert!(
        textes(projet) == textes(&s.project),
        "{board} : un texte a changé"
    );
    let (apres, chevauchements) = reproches(&s, board);
    let neufs: Vec<&String> = apres.difference(&avant).collect();
    let encore = calculer(s.board(board)?, &savoir, dans)?;
    let mut dit = format!(
        "{} fils, {} à cheval, {} tenus, {} nœuds déplacés, {} flèches retournées ; {} jours de naissance en {su:.1?}, calcul {calcul:.1?}, pose {pose:.1?} ; \
         {chevauchements} chevauchements, {} reproches neufs ; un second appui en bouge {}",
        ordre.fils,
        ordre.a_cheval,
        ordre.tenus,
        ordre.places.len(),
        ordre.retournees.len(),
        savoir.naissances.len(),
        neufs.len(),
        encore.places.len(),
    );
    for r in neufs.iter().take(3) {
        dit.push_str(&format!(
            "\n      {}",
            r.chars().take(220).collect::<String>()
        ));
    }
    if dans.is_empty() {
        for x in s.verifier_le_tableau(board).ok()?.chevauchements {
            dit.push_str(&format!("\n   reste : {x:?}"));
        }
    }
    Some((dit, s))
}

/// Un tableau de notes au même niveau, au hasard : le pire cas du calcul.
fn au_hasard(n: usize) {
    let mut h = Hasard::de(587);
    let mut s = Store::new("hasard");
    let cote = 900.0 * (n as f64).sqrt();
    let notes = (0..n).map(|k| {
        let mut a = Annotation::text(
            format!("t{k}"),
            h.reel() * cote,
            h.reel() * cote,
            "une note",
        );
        if let Annotation::Text { width, height, .. } = &mut a {
            (*width, *height) = (Some(600.0), Some(50.0 + h.reel() * 900.0));
        }
        a
    });
    s.project.boards[0].annotations = notes.collect();
    let board = s.project.active_board_id.clone();
    if let Some((dit, _)) = essayer(&s.project, &Provenances::new(), &board, &[]) {
        println!("{n} notes : {dit}");
    }
}

/// Les photos verrouillées de ce tableau, et les membranes qui en portent une, de près ou de loin.
fn verrouillees(b: &Board) -> (usize, usize, usize) {
    let mere = |id: &str| {
        let m = b.annotations.iter().find(|a| a.id() == id);
        m.and_then(|a| a.membrane_id().map(str::to_string))
    };
    let photos = b.images.iter().filter(|i| i.locked);
    let mut portent: HashSet<String> = HashSet::new();
    for i in photos.clone() {
        let mut m = i.membrane_id.clone();
        while let Some(id) = m.filter(|id| portent.insert(id.clone())) {
            m = mere(&id);
        }
    }
    let membranes = b.annotations.iter();
    let toutes = membranes.filter(|a| matches!(a, Annotation::Membrane { .. }));
    (photos.count(), portent.len(), toutes.count())
}

fn retirer(projet: &mut Project, ids: &str) {
    for b in &mut projet.boards {
        let mut partis: HashSet<String> = ids.split(',').map(str::to_string).collect();
        loop {
            let avant = partis.len();
            let dedans = (b.annotations.iter())
                .filter(|a| a.membrane_id().is_some_and(|m| partis.contains(m)))
                .map(|a| a.id().to_string());
            let photos = (b.images.iter())
                .filter(|i| i.membrane_id.as_ref().is_some_and(|m| partis.contains(m)))
                .map(|i| i.id.clone());
            let neufs: Vec<String> = dedans.chain(photos).collect();
            partis.extend(neufs);
            if partis.len() == avant {
                break;
            }
        }
        let tenu = |bout: &Option<String>| bout.as_ref().is_some_and(|i| partis.contains(i));
        b.images.retain(|i| !partis.contains(&i.id));
        b.annotations.retain(|a| {
            let orpheline = matches!(a, Annotation::Arrow { source_id, target_id, .. }
                if tenu(source_id) || tenu(target_id));
            !orpheline && !partis.contains(a.id())
        });
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let lu = |nom: &str| args.iter().find_map(|a| a.strip_prefix(nom));
    if let Some(n) = lu("hasard=") {
        return au_hasard(n.parse().expect("un nombre"));
    }
    let Some(chemin) = args.first() else {
        return eprintln!("usage : essai_ordre <copie.glucose> [ecrire=…] [sans=…] | hasard=<n>");
    };
    if lu("relire").is_some() {
        let d = Instant::now();
        let fichier = std::fs::File::open(chemin).expect("la copie");
        let o = histoire::ouvrir(&mut std::io::BufReader::new(&fichier)).expect("un document");
        println!(
            "ouvrir l'histoire : {:.0?}, {} gestes, {} écrits",
            d.elapsed(),
            o.gestes.len(),
            o.notes.len()
        );
        return;
    }
    let octets = std::fs::read(chemin).expect("la copie");
    let ouvert = histoire::ouvrir(&mut std::io::Cursor::new(&octets)).expect("un document");
    let mut projet = ouvert.projet;
    if let Some(ids) = lu("sans=") {
        retirer(&mut projet, ids);
    }
    let mut range = projet.clone();
    for (k, b) in projet.boards.iter().enumerate() {
        let Some((dit, s)) = essayer(&projet, &ouvert.provenances, &b.id, &[]) else {
            continue;
        };
        let (photos, portent, membranes) = verrouillees(b);
        println!("TABLEAU {} : {dit}", b.id);
        println!("   {photos} photos verrouillées, dans {portent} membranes sur {membranes}");
        range.boards[k] = s.project.boards[k].clone();
        let membranes = (b.annotations.iter()).filter(|a| matches!(a, Annotation::Membrane { .. }));
        for m in membranes {
            let seule = [m.id().to_string()];
            if let Some((dit, _)) = essayer(&projet, &ouvert.provenances, &b.id, &seule) {
                println!("   {} : {dit}", m.id());
            }
        }
    }
    for (sortie, document) in [(lu("ecrire="), &range), (lu("avant="), &projet)] {
        let Some(sortie) = sortie else { continue };
        let mut photos = AssetStore::new();
        for (cle, empreinte) in &ouvert.liens {
            if let Some(t) = ouvert.objets.get(empreinte) {
                let (de, a) = (t.offset as usize, (t.offset + t.longueur) as usize);
                photos.insert(cle.clone(), octets[de..a].to_vec());
            }
        }
        std::fs::write(sortie, glucose_core::persist::encode(document, &photos, 0)).expect("écrit");
    }
}
