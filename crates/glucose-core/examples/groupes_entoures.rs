//! **Les notes qu'une membrane entoure à sa naissance** (fiche 503) : relu geste après geste dans une copie, sans y écrire.
//! Une ligne par geste qui change la place des nœuds, en champs séparés par des tabulations :
//!
//! l'instant (ms) · « h » ou « a » (humain, agent) · le tableau · puis, un champ par nœud changé :
//! `sorte|id|membrane|gauche|haut|largeur|hauteur|source|cible`, ou `-|id` s'il est parti. Les sortes : n (note, post-it), i (photo),
//! m (membrane), f (flèche). La première ligne est l'état de départ. Les membranes exclues, et tout ce qu'elles ont jamais
//! contenu, n'y sont pas. Aucun texte ne sort.
//!
//! ```text
//! cargo run -p glucose-core --example groupes_entoures -- <copie.glucose> <membrane à exclure>… > gestes.tsv
//! ```

use glucose_core::persist::histoire;
use glucose_core::store::journal::{Edit, Slot};
use glucose_core::types::{Annotation, Board, Project};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};

type Etat = HashMap<String, BTreeMap<String, String>>;

/// Un nœud en un champ : ce que la mesure regarde de lui.
fn champ(a: &Annotation) -> String {
    let r = a.rect();
    let boite = r.map_or("|||".to_string(), |r| {
        format!("{:.0}|{:.0}|{:.0}|{:.0}", r.left, r.top, r.width, r.height)
    });
    let (sorte, source, cible) = match a {
        Annotation::Arrow {
            source_id,
            target_id,
            ..
        } => ("f", source_id.as_deref(), target_id.as_deref()),
        Annotation::Membrane { .. } => ("m", None, None),
        _ => ("n", None, None),
    };
    format!(
        "{sorte}|{}|{}|{boite}|{}|{}",
        a.id(),
        a.membrane_id().unwrap_or_default(),
        source.unwrap_or_default(),
        cible.unwrap_or_default()
    )
}

fn du_tableau(b: &Board) -> BTreeMap<String, String> {
    let notes = b.annotations.iter().map(|a| (a.id().to_string(), champ(a)));
    let photos = b.images.iter().map(|i| {
        let (r, m) = (i.rect(), i.membrane_id.as_deref().unwrap_or_default());
        let boite = format!("{:.0}|{:.0}|{:.0}|{:.0}", r.left, r.top, r.width, r.height);
        (i.id.clone(), format!("i|{}|{m}|{boite}||", i.id))
    });
    notes.chain(photos).collect()
}

/// Le nœud n'a jamais été, ni sa mère ni ses aïeules, dans une membrane exclue.
fn permis(champ: &str, exclus: &HashSet<String>) -> bool {
    let mut c = champ.split('|').skip(1);
    let (id, m) = (c.next().unwrap_or(""), c.next().unwrap_or(""));
    !exclus.contains(id) && !exclus.contains(m)
}

/// Une case de l'histoire, remise dans sa liste.
fn poser<T: Clone>(liste: &mut Vec<T>, slot: &Slot<T>) {
    let i = slot.index.min(liste.len());
    match (&slot.before, &slot.after) {
        (None, Some(a)) => liste.insert(i, (**a).clone()),
        (Some(_), Some(a)) if i < liste.len() => liste[i] = (**a).clone(),
        (Some(_), None) if i < liste.len() => {
            liste.remove(i);
        }
        _ => {}
    }
}

/// **Rejoue ce qui place un nœud**, et rien d'autre ; `main` vérifie que la fin est bien celle du document.
fn rejouer(e: &Edit, projet: &mut Project) {
    let le = |projet: &'_ mut Project, id: &str| projet.boards.iter().position(|b| b.id == *id);
    match e {
        Edit::Board { slot } => poser(&mut projet.boards, slot),
        Edit::Annotation { board, slot } => {
            if let Some(i) = le(projet, board) {
                poser(&mut projet.boards[i].annotations, slot);
            }
        }
        Edit::Image { board, slot } => {
            if let Some(i) = le(projet, board) {
                poser(&mut projet.boards[i].images, slot);
            }
        }
        Edit::BoardOrder { whole } => {
            let rang = |b: &Board| whole.after.iter().position(|id| *id == b.id);
            projet.boards.sort_by_key(rang);
        }
        Edit::Translation {
            board,
            delta: (dx, dy),
            images,
            annotations,
            ..
        } => {
            let Some(i) = le(projet, board) else { return };
            let b = &mut projet.boards[i];
            for r in images {
                if let Some(img) = b.images.get_mut(*r as usize) {
                    (img.x, img.y) = (img.x + dx, img.y + dy);
                }
            }
            for r in annotations {
                if let Some(a) = b.annotations.get_mut(*r as usize) {
                    let (x, y) = (a.x() + dx, a.y() + dy);
                    a.move_to(x, y);
                }
            }
        }
        _ => {}
    }
}

/// Le tableau dont ce geste change les nœuds ; vide : peut-être tous.
fn tableau(e: &Edit) -> &str {
    match e {
        Edit::Annotation { board, .. }
        | Edit::Image { board, .. }
        | Edit::Translation { board, .. } => board,
        _ => "",
    }
}

fn dire(
    sortie: &mut impl Write,
    tete: &str,
    avant: &mut Etat,
    (projet, touches): (&Project, &HashSet<&str>),
    exclus: &mut HashSet<String>,
) {
    let touche = |b: &&Board| touches.contains("") || touches.contains(b.id.as_str());
    for b in projet.boards.iter().filter(touche) {
        let la = du_tableau(b);
        // Ce qui entre dans une exclue l'est aussi, d'où qu'il vienne ; jusqu'à ce que plus rien ne s'ajoute.
        loop {
            let neufs: Vec<String> = la
                .iter()
                .filter(|(id, c)| !exclus.contains(*id) && !permis(c, exclus))
                .map(|(id, _)| id.clone())
                .collect();
            if neufs.is_empty() {
                break;
            }
            exclus.extend(neufs);
        }
        let vu = avant.entry(b.id.clone()).or_default();
        let mut champs: Vec<String> = Vec::new();
        for (id, c) in &la {
            if vu.get(id) != Some(c) && !exclus.contains(id) {
                champs.push(c.clone());
            }
        }
        for id in vu.keys().filter(|id| !la.contains_key(*id)) {
            if !exclus.contains(id) {
                champs.push(format!("-|{id}"));
            }
        }
        *vu = la;
        if !champs.is_empty() {
            let _ = writeln!(sortie, "{tete}\t{}\t{}", b.id, champs.join("\t"));
        }
    }
}

fn main() {
    let mut mots = std::env::args().skip(1);
    let chemin = mots.next().expect("un document");
    let mut exclus: HashSet<String> = mots.collect();
    let mut lecteur = BufReader::new(std::fs::File::open(&chemin).expect("le document s'ouvre"));
    let ouvert = histoire::ouvrir(&mut lecteur).expect("il se lit");
    let mut projet = histoire::etat_au_geste(&mut lecteur, &ouvert, 0).expect("le départ");
    let mut avant = Etat::new();
    let mut sortie = std::io::BufWriter::new(std::io::stdout().lock());
    let tous = HashSet::from([""]);
    dire(
        &mut sortie,
        "0\ta",
        &mut avant,
        (&projet, &tous),
        &mut exclus,
    );
    let mut rates = 0;
    for repere in &ouvert.gestes {
        let agent = (ouvert.auteurs.get(&repere.auteur)).is_some_and(|a| a.agent);
        let mut octets = vec![0; repere.tranche.longueur as usize];
        lecteur
            .seek(SeekFrom::Start(repere.tranche.offset))
            .expect("se place");
        lecteur.read_exact(&mut octets).expect("se lit");
        let Ok(geste) = histoire::lire_geste(&octets) else {
            rates += 1;
            continue;
        };
        for e in &geste.transaction.edits {
            rejouer(e, &mut projet);
        }
        let touches: HashSet<&str> = geste.transaction.edits.iter().map(tableau).collect();
        let tete = format!("{}\t{}", repere.instant, if agent { "a" } else { "h" });
        dire(
            &mut sortie,
            &tete,
            &mut avant,
            (&projet, &touches),
            &mut exclus,
        );
    }
    let places = |p: &Project| -> Vec<BTreeMap<String, String>> {
        p.boards.iter().map(du_tableau).collect()
    };
    let juste = places(&projet) == places(&ouvert.projet);
    eprintln!(
        "{} geste(s), {rates} illisible(s) ; la fin est celle du document : {juste}",
        ouvert.gestes.len()
    );
}
